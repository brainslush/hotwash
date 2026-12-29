//! Which pieces to ask for, which to forget, and how far loading is. Knows no browser: the time
//! comes in, and what to ask for goes out.

use std::collections::BTreeMap;

/// How long a view rests before its pieces are asked for.
const REST_MS: f64 = 130.0;
/// How many pieces are on their way at once.
const AT_ONCE: usize = 6;
/// How long a failed piece waits: twice as long each time, up to the longest.
const FIRST_WAIT_MS: f64 = 2_000.0;
const LONGEST_WAIT_MS: f64 = 30_000.0;
/// How long a piece may take before it counts as failed: twice as long each time, so that a slow
/// connection gets it in the end.
const FIRST_LIMIT_MS: f64 = 30_000.0;

#[derive(Debug, Clone, Copy)]
enum State {
    Asked { failures: u16, since_ms: f64 },
    Failed { failures: u16, again_ms: f64 },
    Here { bytes: usize, used: u64 },
}

/// What to do now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask<K> {
    /// Pieces to ask for, the most wanted first.
    pub ask: Vec<K>,
    /// Pieces on their way that nobody wants any more or that take too long.
    pub stop: Vec<K>,
}

/// The pieces a view needs, those on their way and those that are here.
#[derive(Debug)]
pub struct Wanted<K> {
    kept_bytes: usize,
    needed: Vec<K>,
    since_ms: f64,
    pieces: BTreeMap<K, State>,
    /// Counts the views, to know what was used last.
    views: u64,
}

impl<K: Copy + Ord> Wanted<K> {
    /// Nothing yet. At most `kept_bytes` of pieces are kept beside those in view.
    #[must_use]
    pub fn new(kept_bytes: usize) -> Self {
        Self {
            kept_bytes,
            needed: Vec::new(),
            since_ms: f64::NEG_INFINITY,
            pieces: BTreeMap::new(),
            views: 0,
        }
    }

    /// Tells what the view needs now, the most wanted first.
    pub fn view(&mut self, now_ms: f64, needed: Vec<K>) {
        if needed == self.needed {
            return;
        }
        self.needed = needed;
        self.since_ms = now_ms;
        self.views += 1;
        self.mark();
    }

    /// What to ask for now, and what to stop. Nothing before the view has rested, or while
    /// something more important loads (`allowed`).
    pub fn next(&mut self, now_ms: f64, allowed: bool) -> Ask<K> {
        let mut next = Ask {
            ask: Vec::new(),
            stop: Vec::new(),
        };
        if !allowed || now_ms - self.since_ms < REST_MS {
            return next;
        }
        let mut on_the_way = 0;
        for (key, state) in &mut self.pieces {
            let State::Asked { failures, since_ms } = *state else {
                continue;
            };
            let late = now_ms - since_ms >= FIRST_LIMIT_MS * f64::from(failures).exp2();
            if late {
                *state = State::failed(now_ms, failures);
            }
            if late || !self.needed.contains(key) {
                next.stop.push(*key);
            } else {
                on_the_way += 1;
            }
        }
        // Stopped because nobody wants them: that says nothing about the piece.
        self.pieces
            .retain(|key, state| !state.is_asked() || !next.stop.contains(key));
        for key in &self.needed {
            if on_the_way + next.ask.len() >= AT_ONCE {
                break;
            }
            let failures = match self.pieces.get(key) {
                None => 0,
                Some(State::Failed { failures, again_ms }) if *again_ms <= now_ms => *failures,
                Some(_) => continue,
            };
            let since_ms = now_ms;
            self.pieces
                .insert(*key, State::Asked { failures, since_ms });
            next.ask.push(*key);
        }
        next
    }

    /// A piece is here and takes so much memory.
    pub fn arrived(&mut self, key: K, bytes: usize) {
        let used = self.views;
        self.pieces.insert(key, State::Here { bytes, used });
    }

    /// A piece could not be loaded. It is asked for again later if it is still needed then.
    pub fn failed(&mut self, now_ms: f64, key: K) {
        if let Some(State::Asked { failures, .. }) = self.pieces.get(&key).copied() {
            self.pieces.insert(key, State::failed(now_ms, failures));
        }
    }

    /// Those of some pieces that are here, sorted, once none of them is awaited for the first
    /// time. One that failed is not waited for: it joins the others when it comes.
    pub fn ready(&self, pieces: impl IntoIterator<Item = K>) -> Option<Vec<K>> {
        let mut here = Vec::new();
        for key in pieces {
            match self.pieces.get(&key)? {
                State::Here { .. } => here.push(key),
                State::Asked { failures: 0, .. } => return None,
                State::Asked { .. } | State::Failed { .. } => {}
            }
        }
        here.sort_unstable();
        Some(here)
    }

    /// How many pieces of the view failed and are not here yet.
    #[must_use]
    pub fn missing(&self) -> usize {
        let states = self.needed.iter().filter_map(|key| self.pieces.get(key));
        let failed = |state: &&State| match state {
            State::Asked { failures, .. } => *failures > 0,
            State::Failed { .. } => true,
            State::Here { .. } => false,
        };
        states.filter(failed).count()
    }

    /// Forgets pieces if there are too many, the longest unused first and never one in view, and
    /// tells which.
    pub fn dropped(&mut self) -> Vec<K> {
        let here = self.pieces.iter().filter_map(|(key, state)| match state {
            State::Here { bytes, used } => Some((*used, *key, *bytes)),
            _ => None,
        });
        let mut here: Vec<(u64, K, usize)> = here.collect();
        let mut kept: usize = here.iter().map(|(.., bytes)| bytes).sum();
        here.retain(|(_, key, _)| !self.needed.contains(key));
        here.sort_unstable();
        let mut dropped = Vec::new();
        for (_, key, bytes) in here {
            if kept <= self.kept_bytes {
                break;
            }
            kept -= bytes;
            self.pieces.remove(&key);
            dropped.push(key);
        }
        dropped
    }

    /// How many of the view's pieces are here, and how many it needs; none when nothing is
    /// loading. A piece that failed does not count until it is asked for again.
    #[must_use]
    pub fn progress(&self) -> Option<(usize, usize)> {
        let states = || self.needed.iter().map(|key| self.pieces.get(key));
        let loading = states().any(|state| state.is_none_or(State::is_asked));
        let here = states().filter(|s| matches!(s, Some(State::Here { .. })));
        loading.then(|| (here.count(), self.needed.len()))
    }

    fn mark(&mut self) {
        for key in &self.needed {
            if let Some(State::Here { used, .. }) = self.pieces.get_mut(key) {
                *used = self.views;
            }
        }
    }
}

/// How long to wait before another try, after so many failures before the last one.
pub(crate) fn wait_ms(failures: u16) -> f64 {
    (FIRST_WAIT_MS * f64::from(failures).exp2()).min(LONGEST_WAIT_MS)
}

impl State {
    /// It failed once more.
    fn failed(now_ms: f64, failures: u16) -> Self {
        Self::Failed {
            failures: failures.saturating_add(1),
            again_ms: now_ms + wait_ms(failures),
        }
    }

    fn is_asked(&self) -> bool {
        matches!(self, Self::Asked { .. })
    }
}
