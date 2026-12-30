//! A run as the page shows it: which plugins are on, their tables, and the scenes of the minutes.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

use arrow_array::{Array, RecordBatch};
use futures_util::future::join_all;
use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{activate, Load, Need, Plugin, Read, RunTables, Scene, Tables};
use wasm_bindgen_futures::spawn_local;
use web_sys::AbortController;

use crate::api::{self, patiently, ApiError, Rows};
use crate::minutes::Key;
use crate::{RunDetails, Span, Speed, There, Wanted};

/// How much of the tables is kept beside what is needed now.
const KEPT_BYTES: usize = 64 << 20;
/// How many scenes are kept: they hold rows too.
const KEPT_SCENES: usize = 4;

/// The plugins of a build.
pub(crate) type Plugins = Arc<[Box<dyn Plugin>]>;

/// Its rows, or why the server refuses them.
type Answer = Result<Vec<RecordBatch>, String>;

/// The scenes of one minute.
pub(crate) struct Scenes {
    /// Each with the place of its plugin in the build, or why it has none.
    pub(crate) made: Vec<(usize, Made)>,
    /// Why some show less, with the place of the plugin.
    pub(crate) less: Vec<(usize, String)>,
}

/// A scene, or why it could not be made.
type Made = Result<Box<dyn Scene>, String>;

/// A plugin that is on for the run.
struct On {
    plugin: usize,
    /// The tables it reads by the minute.
    windows: Vec<(&'static str, Need)>,
    /// Those it reads whole.
    whole: Tables,
}

/// What is loaded and on its way.
struct Minutes {
    wanted: Wanted<Key>,
    here: BTreeMap<Key, Answer>,
    asked: BTreeMap<Key, AbortController>,
    /// How often one did not come.
    failures: BTreeMap<Key, u16>,
}

/// A run with its tables.
pub(crate) struct RunData {
    details: Rc<RunDetails>,
    plugins: Plugins,
    on: Vec<On>,
    off: Vec<(&'static str, String)>,
    span: Span,
    minutes: Rc<RefCell<Minutes>>,
    /// The last used first, by minute.
    scenes: RefCell<VecDeque<(u32, Rc<Scenes>)>>,
    /// Those of the minute that is still loading, without what may come later.
    first: RefCell<Option<(u32, Rc<Scenes>)>>,
}

impl Drop for RunData {
    fn drop(&mut self) {
        for request in self.minutes.borrow().asked.values() {
            request.abort();
        }
    }
}

impl RunData {
    /// Asks for a run and the tables that are read whole, for as long as it takes. `failed` gets
    /// why it takes long, and nothing once that is over.
    ///
    /// # Errors
    /// [`ApiError`] when the server refuses the run.
    pub(crate) async fn open(
        id: &str,
        plugins: Plugins,
        failed: impl Fn(Option<ApiError>),
    ) -> Result<Self, ApiError> {
        let details = patiently(|| api::details(id), &failed).await?;
        let files = details.tables().iter().filter(|table| !table.derived);
        let recorded = RunTables::new(files.map(|table| table.name.clone()), details.plugins());
        let (mut on, mut off) = (Vec::new(), Vec::new());
        for (place, plugin) in plugins.iter().enumerate() {
            match activate(plugin.as_ref(), &recorded) {
                Ok(reads) => on.push((place, reads)),
                Err(why) => off.push((plugin.name(), why.to_string())),
            }
        }
        let whole = whole_tables(&details, &on, &failed).await;
        let mut complete = Vec::new();
        for (plugin, reads) in on {
            match tables_of(&reads, &whole) {
                Ok(whole) => complete.push((plugin, reads, whole)),
                Err(why) => off.push((plugins[plugin].name(), why)),
            }
        }
        let reads: Vec<Read> = complete
            .iter()
            .flat_map(|(_, reads, _)| reads)
            .copied()
            .collect();
        let span = Span::new(details.t0(), details.end(), details.gap(), &reads);
        let on = complete.into_iter().map(|(plugin, reads, whole)| On {
            plugin,
            windows: windows(&reads).collect(),
            whole,
        });
        Ok(Self {
            details: Rc::new(details),
            on: on.collect(),
            off,
            span,
            plugins,
            minutes: Rc::new(RefCell::new(Minutes {
                wanted: Wanted::new(KEPT_BYTES),
                here: BTreeMap::new(),
                asked: BTreeMap::new(),
                failures: BTreeMap::new(),
            })),
            scenes: RefCell::default(),
            first: RefCell::default(),
        })
    }

    /// What the server says about it.
    pub(crate) fn details(&self) -> &RunDetails {
        &self.details
    }

    /// The plugins that are on: their places in the build and the tables they read whole.
    pub(crate) fn on(&self) -> impl Iterator<Item = (usize, &Tables)> {
        self.on.iter().map(|on| (on.plugin, &on.whole))
    }

    /// A plugin of the build by its place.
    pub(crate) fn plugin(&self, place: usize) -> &dyn Plugin {
        self.plugins[place].as_ref()
    }

    /// The plugins that are off, and why.
    pub(crate) fn off(&self) -> &[(&'static str, String)] {
        &self.off
    }

    /// The scenes of a moment, or none while their tables load, and whether all of these are here.
    /// Without some that no plugin must have the scenes show less. To be called for every picture:
    /// it asks for what is needed and forgets what is not.
    pub(crate) fn frame(
        &self,
        now_ms: f64,
        t: MissionTime,
        speed: Speed,
    ) -> (Option<Rc<Scenes>>, bool) {
        self.load(now_ms, t, speed);
        let own = self.span.own(t);
        let mut scenes = self.scenes.borrow_mut();
        if let Some(at) = scenes.iter().position(|(minute, _)| *minute == own) {
            let found = scenes.remove(at);
            scenes.extend(found);
            scenes.rotate_right(1);
            return (scenes.front().map(|(_, found)| found.clone()), true);
        }
        let loaded = self.minutes.borrow();
        let there = self.span.there(t, |key| loaded.here.contains_key(&key));
        let make = || {
            let mut less = Vec::new();
            let scene = |on: &On| (on.plugin, self.scene(on, &loaded, t, &mut less));
            let made = self.on.iter().map(scene).collect();
            Rc::new(Scenes { made, less })
        };
        let mut first = self.first.borrow_mut();
        match there {
            There::Nothing => (None, false),
            There::Enough => {
                if first.as_ref().is_none_or(|(minute, _)| *minute != own) {
                    *first = Some((own, make()));
                }
                (first.as_ref().map(|(_, scenes)| scenes.clone()), false)
            }
            There::All => {
                *first = None;
                let new = make();
                scenes.push_front((own, new.clone()));
                scenes.truncate(KEPT_SCENES);
                (Some(new), true)
            }
        }
    }

    /// Whether something that is needed did not come and is asked for again.
    pub(crate) fn trouble(&self) -> bool {
        self.minutes.borrow().wanted.missing() > 0
    }

    /// `less` gets the refused tables that the plugin can do without.
    fn scene(
        &self,
        on: &On,
        loaded: &Minutes,
        t: MissionTime,
        less: &mut Vec<(usize, String)>,
    ) -> Made {
        let mut tables = on.whole.clone();
        for (table, need) in &on.windows {
            let answers = self
                .span
                .minutes(t, table)
                .map(|m| loaded.here.get(&(m, *table)));
            // One that is still loading is left out: no plugin must have it.
            let Some(answers) = answers.collect::<Option<Vec<_>>>() else {
                continue;
            };
            let rows: Result<Vec<_>, _> = answers.into_iter().map(Result::as_ref).collect();
            match (rows, need) {
                (Ok(rows), _) => {
                    let rows = rows.into_iter().flatten().cloned().collect();
                    tables.insert((*table).to_owned(), rows);
                }
                (Err(why), Need::Must) => return Err(refused(table, why)),
                (Err(why), Need::May) => less.push((on.plugin, refused(table, why))),
            }
        }
        let scene = self.plugins[on.plugin].scene(&tables, self.details.gap());
        scene.map_err(|why| why.to_string())
    }

    fn load(&self, now_ms: f64, t: MissionTime, speed: Speed) {
        let mut minutes = self.minutes.borrow_mut();
        let is_here = |key| minutes.here.contains_key(&key);
        let needed = self.span.needed(t, speed, is_here);
        minutes.wanted.view(now_ms, needed);
        let next = minutes.wanted.next(now_ms, true);
        for key in next.stop {
            if let Some(request) = minutes.asked.remove(&key) {
                request.abort();
            }
        }
        for key in minutes.wanted.dropped() {
            minutes.here.remove(&key);
        }
        drop(minutes);
        for key in next.ask {
            self.ask(key);
        }
    }

    fn ask(&self, key: Key) {
        // Without one the request just cannot be stopped.
        let stop = AbortController::new().ok();
        let signal = stop.as_ref().map(AbortController::signal);
        if let Some(stop) = stop {
            self.minutes.borrow_mut().asked.insert(key, stop);
        }
        let (minutes, details) = (self.minutes.clone(), self.details.clone());
        spawn_local(async move {
            let (minute, table) = key;
            let rows = Rows::Minute(minute);
            let answer = api::table(&details, table, rows, signal.as_ref()).await;
            if signal.is_some_and(|signal| signal.aborted()) {
                return;
            }
            let mut minutes = minutes.borrow_mut();
            minutes.asked.remove(&key);
            let failures = minutes.failures.get(&key).copied().unwrap_or(0);
            match answer {
                Err(why) if why.is_passing(failures) => {
                    minutes.failures.insert(key, failures.saturating_add(1));
                    minutes.wanted.failed(api::now_ms(), key);
                }
                answer => {
                    minutes.failures.remove(&key);
                    let bytes = answer.as_ref().map_or(0, |rows| bytes(rows));
                    minutes.wanted.arrived(key, bytes);
                    minutes
                        .here
                        .insert(key, answer.map_err(|why| why.to_string()));
                }
            }
        });
    }
}

/// All tables that any of the plugins reads whole, or why the server refuses them.
async fn whole_tables(
    details: &RunDetails,
    on: &[(usize, Vec<Read>)],
    failed: &impl Fn(Option<ApiError>),
) -> BTreeMap<&'static str, Answer> {
    let reads = on.iter().flat_map(|(_, reads)| reads);
    let names: BTreeSet<&'static str> = reads
        .filter(|read| read.load == Load::Whole)
        .map(|read| read.table)
        .collect();
    let ask = |table: &'static str| async move {
        let rows = patiently(|| api::table(details, table, Rows::Whole, None), failed).await;
        (table, rows.map_err(|why| why.to_string()))
    };
    join_all(names.into_iter().map(ask))
        .await
        .into_iter()
        .collect()
}

/// The tables a plugin reads whole, or why it cannot have them.
fn tables_of(reads: &[Read], whole: &BTreeMap<&'static str, Answer>) -> Result<Tables, String> {
    let mut tables = Tables::default();
    for read in reads.iter().filter(|read| read.load == Load::Whole) {
        match whole.get(read.table) {
            Some(Ok(rows)) => tables.insert(read.table.to_owned(), rows.clone()),
            Some(Err(why)) => return Err(refused(read.table, why)),
            None => {}
        }
    }
    Ok(tables)
}

fn windows(reads: &[Read]) -> impl Iterator<Item = (&'static str, Need)> + '_ {
    let windows = reads.iter().filter(|read| read.load != Load::Whole);
    windows.map(|read| (read.table, read.need))
}

fn refused(table: &str, why: &str) -> String {
    format!("table {table}: {why}")
}

/// The memory of the rows themselves: batches of one reply share theirs, and the size arrow gives
/// for the arrays counts it for each column.
fn bytes(rows: &[RecordBatch]) -> usize {
    let columns = rows.iter().flat_map(RecordBatch::columns);
    let sizes = columns.map(|column| column.to_data().get_slice_memory_size().unwrap_or(0));
    sizes.sum()
}
