//! What the inbox takes, and when it shows it.
#![expect(clippy::unwrap_used, reason = "a failure fails the test")]

use std::fs::{self, File, FileTimes};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use arma_terrain_pack::Digest;
use hotwash_store::{
    Checksum, Inbox, InboxError, Maps, Progress, RunId, Runs, SharedPart, Target, TerrainName,
};
use hotwash_synth::{write_map, MapPlan};
use proptest::prelude::*;

/// What a sender has: names and contents.
type Files = Vec<(String, Vec<u8>)>;

const POSITIONS: &str = "core.s.parquet";
const DAY: u64 = 24 * 3600;

struct Place {
    folder: tempfile::TempDir,
}

impl Place {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("runs")).unwrap();
        fs::create_dir(folder.path().join("maps")).unwrap();
        Self { folder }
    }

    fn runs(&self) -> PathBuf {
        self.folder.path().join("runs")
    }

    fn maps(&self) -> PathBuf {
        self.folder.path().join("maps")
    }

    fn inbox(&self) -> Inbox {
        Inbox::new(self.runs(), self.maps(), Vec::new())
    }

    fn inbox_for(&self, parts: &[SharedPart]) -> Inbox {
        Inbox::new(self.runs(), self.maps(), parts.to_vec())
    }

    /// The pack `round` as the viewer finds it.
    fn round(&self) -> hotwash_store::Map {
        let maps = Maps::new(self.maps());
        let (name, version) = round();
        maps.get(&name, version).unwrap().unwrap()
    }

    fn names(&self) -> Vec<String> {
        let entries = fs::read_dir(self.runs()).unwrap();
        let name = |entry: std::io::Result<fs::DirEntry>| entry.unwrap().file_name();
        let mut names: Vec<String> = entries
            .map(|entry| name(entry).into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

/// The files of a finished run, as a sender reads them.
fn fight() -> Files {
    let folder = tempfile::tempdir().unwrap();
    let run = hotwash_synth::write_fight(folder.path()).unwrap();
    let files = fs::read_dir(run).unwrap().map(|entry| {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        (name, fs::read(entry.path()).unwrap())
    });
    files.collect()
}

fn digest(bytes: &[u8]) -> String {
    Digest::of(bytes).to_string()
}

fn entry(name: &str, bytes: u64, sha256: &str) -> serde_json::Value {
    serde_json::json!({"name": name, "bytes": bytes, "sha256": sha256})
}

fn list_of(files: Vec<serde_json::Value>) -> Vec<u8> {
    let files = ("files".to_owned(), serde_json::Value::Array(files));
    let list: serde_json::Map<_, _> = [files].into_iter().collect();
    serde_json::Value::Object(list).to_string().into_bytes()
}

fn list(files: &Files) -> Vec<u8> {
    let one = |(name, bytes): &(String, Vec<u8>)| entry(name, bytes.len() as u64, &digest(bytes));
    list_of(files.iter().map(one).collect())
}

fn target(run: &str) -> Target {
    Target::Run(RunId::try_from(run).unwrap())
}

fn set(files: &mut Files, name: &str, bytes: Vec<u8>) {
    let file = files.iter_mut().find(|(n, _)| n == name).unwrap();
    file.1 = bytes;
}

fn content<'a>(files: &'a Files, name: &str) -> &'a [u8] {
    &files.iter().find(|(n, _)| n == name).unwrap().1
}

fn begin_and_send(inbox: &Inbox, target: &Target, files: &Files) {
    inbox.begin(target, &list(files)).unwrap();
    for (name, bytes) in files {
        inbox.append(target, name, 0, bytes).unwrap();
    }
}

fn files_of(folder: &Path) -> Vec<std::ffi::OsString> {
    let entries = fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name()).collect();
    names.sort();
    names
}

/// How much there is of each file.
fn held(progress: Progress) -> Vec<(String, u64)> {
    match progress {
        Progress::Open(files) => files.into_iter().map(|f| (f.name, f.have)).collect(),
        Progress::Shown => panic!("it is shown"),
    }
}

fn have(progress: Progress, name: &str) -> u64 {
    let files = held(progress);
    files.iter().find(|(n, _)| n == name).unwrap().1
}

fn all_runs(folder: &Path) -> Runs {
    Runs::new(folder.to_owned(), Duration::from_secs(3600))
}

fn age(path: &Path, seconds: u64) {
    let then = SystemTime::now() - Duration::from_secs(seconds);
    let times = FileTimes::new().set_modified(then);
    File::open(path).unwrap().set_times(times).unwrap();
}

#[test]
fn an_upload_goes_on_inside_a_file() {
    let (place, files, run) = (Place::new(), fight(), target("night"));
    let inbox = place.inbox();
    inbox.begin(&run, &list(&files)).unwrap();
    let positions = content(&files, POSITIONS);
    inbox
        .append(&run, POSITIONS, 0, &positions[..1000])
        .unwrap();

    // The program was started again.
    let inbox = place.inbox();
    let there = held(inbox.begin(&run, &list(&files)).unwrap());
    assert_eq!(there.len(), files.len());
    for (name, have) in there {
        assert_eq!(have, if name == POSITIONS { 1000 } else { 0 }, "{name}");
    }
    inbox
        .append(&run, POSITIONS, 1000, &positions[1000..])
        .unwrap();
    for (name, bytes) in files.iter().filter(|(name, _)| name != POSITIONS) {
        inbox.append(&run, name, 0, bytes).unwrap();
    }
    assert_eq!(inbox.finish(&run).unwrap(), Progress::Shown);
    for (name, bytes) in &files {
        let arrived = fs::read(place.runs().join("night").join(name)).unwrap();
        assert!(&arrived == bytes, "{name}");
    }
}

#[test]
fn nothing_is_listed_before_the_finish() {
    let (place, files, run) = (Place::new(), fight(), target("night"));
    let (inbox, runs) = (place.inbox(), all_runs(&place.runs()));
    let listed = || {
        runs.look_now();
        runs.list().unwrap().len()
    };
    begin_and_send(&inbox, &run, &files);
    assert_eq!(listed(), 0);
    inbox.finish(&run).unwrap();
    assert_eq!(listed(), 1);
    let Target::Run(id) = &run else {
        unreachable!()
    };
    inbox.remove(id).unwrap();
    assert_eq!(listed(), 0);
    assert_eq!(place.names(), Vec::<String>::new());
    // There is none, which is what was asked for.
    inbox.remove(id).unwrap();
}

#[test]
fn a_piece_belongs_where_the_last_one_ended() {
    let (place, files, run) = (Place::new(), fight(), target("night"));
    let inbox = place.inbox();
    let early = inbox.append(&run, POSITIONS, 0, b"piece");
    assert!(matches!(early, Err(InboxError::Unknown)));
    inbox.begin(&run, &list(&files)).unwrap();
    let piece = &content(&files, POSITIONS)[..10];
    let far = inbox.append(&run, POSITIONS, 5, piece);
    assert!(matches!(far, Err(InboxError::WrongPlace { have: 0 })));
    assert_eq!(
        have(inbox.append(&run, POSITIONS, 0, piece).unwrap(), POSITIONS),
        10
    );
    let twice = inbox.append(&run, POSITIONS, 0, piece);
    assert!(matches!(twice, Err(InboxError::WrongPlace { have: 10 })));
    let more = vec![0; content(&files, POSITIONS).len()];
    let more = inbox.append(&run, POSITIONS, 10, &more);
    assert!(matches!(more, Err(InboxError::List(_))));
    let other = inbox.append(&run, "core.other.parquet", 0, piece);
    assert!(matches!(other, Err(InboxError::Unknown)));
    let Err(InboxError::Incomplete(files)) = inbox.finish(&run) else {
        panic!("a run with missing bytes")
    };
    assert_eq!(have(Progress::Open(files), POSITIONS), 10);
}

#[test]
fn only_files_of_a_run_are_taken() {
    let place = Place::new();
    let inbox = place.inbox();
    let sum = "0".repeat(64);
    let with = |more: Vec<serde_json::Value>| {
        let must = ["run.json", "core.end.parquet"].map(|name| entry(name, 1, &sum));
        list_of(must.into_iter().chain(more).collect())
    };
    let named = |name: &str| with(vec![entry(name, 1, &sum)]);
    let many = |n: usize| {
        let one = |i| entry(&format!("demo.t{i}.parquet"), 1, &sum);
        with((0..n).map(one).collect())
    };
    let bytes = |n: u64| with(vec![entry("core.s.parquet", n, &sum)]);
    let refused = |list: &[u8]| match inbox.begin(&target("night"), list) {
        Err(InboxError::List(_)) => "list",
        Err(InboxError::TooLarge) => "large",
        other => panic!("{other:?}"),
    };
    for name in [
        "../run.json",
        "run.lock",
        "core.s/part-0001.parquet",
        ".uploaded",
        "x.txt",
        "CORE.S.parquet",
        "run.json",
    ] {
        assert_eq!(refused(&named(name)), "list", "{name}");
    }
    for only in ["run.json", "core.end.parquet"] {
        assert_eq!(refused(&list_of(vec![entry(only, 1, &sum)])), "list");
    }
    assert_eq!(refused(&bytes(0)), "list");
    let short = entry("core.s.parquet", 1, &sum[1..]);
    assert_eq!(refused(&with(vec![short])), "list");
    assert_eq!(refused(b"{"), "list");
    assert_eq!(refused(&many(511)), "large");
    assert_eq!(refused(&bytes((2 << 30) - 1)), "large");
    assert_eq!(
        refused(&with(vec![entry("core.s.parquet", u64::MAX, &sum)])),
        "large"
    );
    assert_eq!(place.names(), Vec::<String>::new());
    // Neither limit is reached.
    inbox.begin(&target("night"), &many(510)).unwrap();
    inbox
        .begin(&target("night"), &bytes((2 << 30) - 2))
        .unwrap();
    let long = inbox.begin(&target(&"x".repeat(201)), &many(1));
    assert!(matches!(long, Err(InboxError::List(_))));
}

#[test]
fn a_wrong_file_is_named_and_sent_again() {
    let (place, files, run) = (Place::new(), fight(), target("night"));
    let inbox = place.inbox();
    let mut wrong = files.clone();
    let mut bytes = content(&files, POSITIONS).to_vec();
    bytes[7] ^= 1;
    set(&mut wrong, POSITIONS, bytes);
    inbox.begin(&run, &list(&files)).unwrap();
    for (name, bytes) in &wrong {
        inbox.append(&run, name, 0, bytes).unwrap();
    }
    let Err(InboxError::WrongDigest(there)) = inbox.finish(&run) else {
        panic!("a file with another digest")
    };
    for (name, have) in held(Progress::Open(there)) {
        let whole = content(&files, &name).len() as u64;
        assert_eq!(have, if name == POSITIONS { 0 } else { whole }, "{name}");
    }
    let right = content(&files, POSITIONS);
    inbox.append(&run, POSITIONS, 0, right).unwrap();
    assert_eq!(inbox.finish(&run).unwrap(), Progress::Shown);
}

#[test]
fn what_cannot_be_read_is_not_shown() {
    let newer = br#"{"format":"99.0","run":"x","plugins":[]}"#.to_vec();
    for (name, bytes) in [("run.json", newer), (POSITIONS, vec![7; 100])] {
        let (place, mut files, run) = (Place::new(), fight(), target("night"));
        let inbox = place.inbox();
        set(&mut files, name, bytes);
        begin_and_send(&inbox, &run, &files);
        // It stays, for a viewer that can read it.
        for _ in 0..2 {
            let finish = inbox.finish(&run);
            assert!(matches!(finish, Err(InboxError::Unreadable(_))), "{name}");
        }
        assert_eq!(all_runs(&place.runs()).list().unwrap().len(), 0);
    }
}

#[test]
fn another_list_starts_over_and_a_shown_run_stays() {
    let (place, files, run) = (Place::new(), fight(), target("night"));
    let inbox = place.inbox();
    let mut other = files.clone();
    set(&mut other, POSITIONS, vec![7; 100]);
    begin_and_send(&inbox, &run, &other);
    let there = held(inbox.begin(&run, &list(&files)).unwrap());
    assert!(there.iter().all(|(_, have)| *have == 0));
    for (name, bytes) in &files {
        inbox.append(&run, name, 0, bytes).unwrap();
    }
    inbox.finish(&run).unwrap();
    // In another order it is the same list.
    let turned: Files = files.iter().rev().cloned().collect();
    assert_eq!(inbox.begin(&run, &list(&turned)).unwrap(), Progress::Shown);
    assert_eq!(inbox.finish(&run).unwrap(), Progress::Shown);
    let other = inbox.begin(&run, &list(&other));
    assert!(matches!(other, Err(InboxError::Exists)));
    assert_eq!(place.names(), ["night"]);
}

#[test]
fn what_did_not_come_by_upload_is_never_touched() {
    let place = Place::new();
    let inbox = place.inbox();
    let recorded = hotwash_synth::write_fight(&place.runs()).unwrap();
    let recording = place.runs().join("now");
    fs::create_dir(&recording).unwrap();
    fs::write(recording.join("run.json"), "{}").unwrap();
    let before = [files_of(&recorded), files_of(&recording)];
    for run in ["fight", "now"] {
        let begin = inbox.begin(&target(run), &list(&fight()));
        assert!(matches!(begin, Err(InboxError::Exists)), "{run}");
        let remove = inbox.remove(&RunId::try_from(run).unwrap());
        assert!(matches!(remove, Err(InboxError::NotUploaded)), "{run}");
    }
    // One that appears while the upload is open.
    let (files, late) = (fight(), target("late"));
    begin_and_send(&inbox, &late, &files);
    fs::create_dir(place.runs().join("late")).unwrap();
    assert!(matches!(inbox.finish(&late), Err(InboxError::Exists)));
    assert_eq!([files_of(&recorded), files_of(&recording)], before);
}

#[test]
fn a_finish_cut_short_can_be_repeated() {
    let (place, files, run) = (Place::new(), fight(), target("night"));
    begin_and_send(&place.inbox(), &run, &files);
    assert_eq!(place.names(), [".upload-night"]);
    assert_eq!(place.inbox().finish(&run).unwrap(), Progress::Shown);
    assert_eq!(place.names(), ["night"]);
}

#[cfg(target_os = "linux")]
#[test]
fn a_full_disk_keeps_the_upload() {
    let (place, files, run) = (Place::new(), fight(), target("night"));
    let inbox = place.inbox();
    inbox.begin(&run, &list(&files)).unwrap();
    let file = place.runs().join(".upload-night").join(POSITIONS);
    std::os::unix::fs::symlink("/dev/full", &file).unwrap();
    let full = inbox.append(&run, POSITIONS, 0, content(&files, POSITIONS));
    let Err(InboxError::Io(why)) = full else {
        panic!("{full:?}")
    };
    assert_eq!(why.kind(), ErrorKind::StorageFull);
    fs::remove_file(file).unwrap();
    for (name, bytes) in &files {
        inbox.append(&run, name, 0, bytes).unwrap();
    }
    assert_eq!(inbox.finish(&run).unwrap(), Progress::Shown);
}

#[test]
fn old_open_uploads_go() {
    let (place, files) = (Place::new(), fight());
    let inbox = place.inbox();
    for (run, days) in [("old", 8), ("recent", 6), ("going", 8)] {
        begin_and_send(&inbox, &target(run), &files);
        let folder = place.runs().join(format!(".upload-{run}"));
        for entry in fs::read_dir(&folder).unwrap() {
            age(&entry.unwrap().path(), days * DAY);
        }
        age(&folder, days * DAY);
    }
    // A piece came just now.
    let piece = place.runs().join(".upload-going").join(POSITIONS);
    age(&piece, 60);
    fs::create_dir(place.runs().join(".removed-x")).unwrap();
    inbox.sweep().unwrap();
    assert_eq!(place.names(), [".upload-going", ".upload-recent"]);
}

fn round() -> (TerrainName, Checksum) {
    let version = Checksum::new([1; 20]);
    (TerrainName::new("round").unwrap(), version)
}

fn round_target() -> Target {
    let (name, version) = round();
    Target::Map(name, version)
}

/// A pack as a sender reads it: its index, and its files with it.
fn pack(samples: u32) -> (Vec<u8>, Files) {
    let folder = tempfile::tempdir().unwrap();
    let plan = MapPlan {
        samples,
        ..MapPlan::round("round")
    };
    let terrain = write_map(folder.path(), &plan).unwrap();
    let dir = terrain.folder(folder.path());
    let files = fs::read_dir(&dir).unwrap().map(|entry| {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        (name, fs::read(entry.path()).unwrap())
    });
    (fs::read(dir.join("index.json")).unwrap(), files.collect())
}

/// Sends what is wanted and not there, and says what that was: the parts' names.
fn send_wanted(inbox: &Inbox, index: &[u8], files: &Files) -> Vec<String> {
    let target = round_target();
    let Progress::Open(wanted) = inbox.begin(&target, index).unwrap() else {
        panic!("it is shown")
    };
    let mut sent = Vec::new();
    for file in wanted.iter().filter(|file| file.have == 0) {
        let bytes = content(files, &file.name);
        inbox.append(&target, &file.name, 0, bytes).unwrap();
        sent.push(file.name.split('.').next().unwrap().to_owned());
    }
    sent.sort();
    sent
}

#[test]
fn a_map_arrives_with_the_parts_asked_for() {
    let (place, (index, files)) = (Place::new(), pack(600));
    let inbox = place.inbox_for(&[SharedPart::Heights, SharedPart::Roads]);
    assert_eq!(send_wanted(&inbox, &index, &files), ["heights", "roads"]);
    let (name, version) = round();
    let maps = Maps::new(place.maps());
    assert_eq!(maps.versions(&name).unwrap(), []);
    assert_eq!(inbox.finish(&round_target()).unwrap(), Progress::Shown);
    assert_eq!(maps.versions(&name).unwrap(), [version]);
    let map = place.round();
    assert!(map.has(SharedPart::Heights) && map.has(SharedPart::Roads));
    assert!(!map.has(SharedPart::Water));
    let begun = inbox.begin(&round_target(), &index).unwrap();
    assert_eq!(begun, Progress::Shown);

    // A later program reads more.
    let inbox = place.inbox_for(&[SharedPart::Heights, SharedPart::Roads, SharedPart::Water]);
    assert_eq!(send_wanted(&inbox, &index, &files), ["water"]);
    inbox.finish(&round_target()).unwrap();
    assert!(place.round().has(SharedPart::Water));
}

#[test]
fn an_update_keeps_what_did_not_change() {
    let place = Place::new();
    let inbox = place.inbox_for(&[SharedPart::Heights, SharedPart::Water]);
    let cols = || place.round().heights().unwrap().unwrap().cols();
    let (index, files) = pack(600);
    send_wanted(&inbox, &index, &files);
    inbox.finish(&round_target()).unwrap();

    let (name, version) = round();
    let dir = place.maps().join(name.as_str()).join(version.to_string());
    let heights = || {
        let names = fs::read_dir(&dir).unwrap();
        let names = names.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        names.filter(|name| name.starts_with("heights.")).count()
    };
    // The water lies elsewhere too when the map is larger.
    let (index, files) = pack(700);
    assert_eq!(send_wanted(&inbox, &index, &files), ["heights", "water"]);
    assert_eq!(cols(), 600);
    inbox.finish(&round_target()).unwrap();
    assert_eq!(cols(), 700);
    // Somebody may still be reading the old ones.
    assert_eq!(heights(), 2);

    age(&dir.join(".uploaded"), 2 * DAY);
    let (index, files) = pack(800);
    send_wanted(&inbox, &index, &files);
    inbox.finish(&round_target()).unwrap();
    assert_eq!((cols(), heights()), (800, 2));

    // One that only an older program could read can be replaced too.
    for name in ["index.json", ".uploaded"] {
        fs::write(dir.join(name), "{}").unwrap();
    }
    let (index, files) = pack(900);
    send_wanted(&inbox, &index, &files);
    inbox.finish(&round_target()).unwrap();
    assert_eq!(cols(), 900);
}

/// The folder of the pack `round`.
fn round_dir(place: &Place) -> PathBuf {
    let (name, version) = round();
    place.maps().join(name.as_str()).join(version.to_string())
}

#[test]
fn an_update_cut_short_can_be_finished() {
    // What it does not get past: the new index, then the new mark.
    for stuck in [".index.json.tmp", "..uploaded.tmp"] {
        let place = Place::new();
        let inbox = place.inbox_for(&[SharedPart::Heights, SharedPart::Water]);
        let (index, files) = pack(600);
        send_wanted(&inbox, &index, &files);
        inbox.finish(&round_target()).unwrap();
        let dir = round_dir(&place);
        age(&dir.join(".uploaded"), 2 * DAY);

        let (index, files) = pack(700);
        send_wanted(&inbox, &index, &files);
        fs::create_dir(dir.join(stuck)).unwrap();
        let finish = inbox.finish(&round_target());
        assert!(matches!(finish, Err(InboxError::Io(_))), "{stuck}");
        // Whichever index is there, its files are.
        assert!(place.round().has(SharedPart::Heights), "{stuck}");
        fs::remove_dir(dir.join(stuck)).unwrap();

        let inbox = place.inbox_for(&[SharedPart::Heights, SharedPart::Water]);
        // Nothing has to be sent again.
        if let Progress::Open(files) = inbox.begin(&round_target(), &index).unwrap() {
            assert!(files.iter().all(|f| f.have == f.bytes), "{stuck}");
        }
        assert_eq!(inbox.finish(&round_target()).unwrap(), Progress::Shown);
        let map = place.round();
        assert_eq!(map.heights().unwrap().unwrap().cols(), 700, "{stuck}");
        assert!(map.has(SharedPart::Water), "{stuck}");
    }
}

#[test]
fn a_map_can_go_back_to_what_it_was() {
    let place = Place::new();
    let inbox = place.inbox_for(&[SharedPart::Heights, SharedPart::Water]);
    let (first, second) = (pack(600), pack(700));
    for (index, files) in [&first, &second, &first] {
        send_wanted(&inbox, index, files);
        inbox.finish(&round_target()).unwrap();
        age(&round_dir(&place).join(".uploaded"), 2 * DAY);
    }
    let map = place.round();
    assert_eq!(map.heights().unwrap().unwrap().cols(), 600);
    assert!(map.has(SharedPart::Water));
}

#[test]
fn a_map_a_baker_added_to_is_left_alone() {
    let place = Place::new();
    let inbox = place.inbox_for(&[SharedPart::Heights]);
    let (index, files) = pack(600);
    send_wanted(&inbox, &index, &files);
    inbox.finish(&round_target()).unwrap();
    let (other, other_files) = pack(700);

    // One is at work.
    send_wanted(&inbox, &other, &other_files);
    let lock = File::create(round_dir(&place).join(".lock")).unwrap();
    lock.lock().unwrap();
    let finish = inbox.finish(&round_target());
    assert!(matches!(finish, Err(InboxError::Exists)));
    // It writes the parts that were not uploaded.
    drop(lock);
    // First the index stays the same, then it is another.
    for samples in [600, 800] {
        let plan = MapPlan {
            samples,
            ..MapPlan::round("round")
        };
        write_map(&place.maps(), &plan).unwrap();
        let before = files_of(&round_dir(&place));
        let finish = inbox.finish(&round_target());
        assert!(matches!(finish, Err(InboxError::Exists)), "{samples}");
        let begin = inbox.begin(&round_target(), &other);
        assert!(matches!(begin, Err(InboxError::Exists)), "{samples}");
        assert_eq!(files_of(&round_dir(&place)), before);
        assert!(place.round().has(SharedPart::Places));
    }
}

#[test]
fn an_index_must_fit_its_place() {
    let place = Place::new();
    let inbox = place.inbox_for(&[SharedPart::Heights]);
    let (index, _) = pack(600);
    let (name, version) = round();
    let other = TerrainName::new("other").unwrap();
    for (target, index) in [
        (Target::Map(other, version), &index[..]),
        (Target::Map(name, Checksum::new([2; 20])), &index[..]),
        (round_target(), b"{}"),
    ] {
        let begin = inbox.begin(&target, index);
        assert!(matches!(begin, Err(InboxError::List(_))), "{target:?}");
    }
    assert_eq!(fs::read_dir(place.maps()).unwrap().count(), 0);
}

#[test]
fn a_baked_pack_is_never_changed() {
    let place = Place::new();
    let inbox = place.inbox_for(&[SharedPart::Heights]);
    let (index, _) = pack(700);
    let terrain = write_map(&place.maps(), &MapPlan::round("round")).unwrap();
    let begin = inbox.begin(&round_target(), &index);
    assert!(matches!(begin, Err(InboxError::Exists)));
    assert_eq!(place.round().heights().unwrap().unwrap().cols(), 600);
    // One that is just being baked.
    let dir = terrain.folder(&place.maps());
    fs::remove_dir_all(&dir).unwrap();
    fs::create_dir(&dir).unwrap();
    File::create(dir.join(".lock")).unwrap();
    let begin = inbox.begin(&round_target(), &index);
    assert!(matches!(begin, Err(InboxError::Exists)));
}

proptest! {
    #[test]
    fn any_list_is_parsed_or_refused(
        noise in proptest::collection::vec(any::<u8>(), 0..200),
        name in "[a-zA-Z./_]{0,12}(\\.parquet)?",
        bytes in any::<u64>(),
    ) {
        let place = Place::new();
        let inbox = place.inbox();
        let run = target("night");
        prop_assert!(inbox.begin(&run, &noise).is_err());
        let sum = "0".repeat(64);
        let files = ["run.json", "core.end.parquet"].map(|name| entry(name, 1, &sum));
        let files = files.into_iter().chain([entry(&name, bytes, &sum)]).collect();
        if let Ok(progress) = inbox.begin(&run, &list_of(files)) {
            for (name, _) in held(progress) {
                let plain = !name.starts_with('.') && !name.contains('/');
                prop_assert!(plain, "{name}");
            }
        }
    }
}
