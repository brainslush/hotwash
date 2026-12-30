//! The address of the page: which page, and which moment of a run.
//!
//! `/run/<id>?t=1:10:00&at=3266,3742&wide=420&look=game&pick=man.12&core.side=west`

use std::fmt::Write as _;

use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::ThingId;

use crate::{clock, Camera, Choices, Look};

/// The least and the most metres across a view.
const WIDE_M: std::ops::RangeInclusive<f64> = 1.0..=100_000.0;
/// No place is farther from the corner of a map than this.
const FARTHEST_M: f64 = 1_000_000.0;

/// Which page an address is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    /// The runs.
    List,
    /// A run on its map.
    Run(String),
    /// The tables of a run.
    Tables(String),
    /// None there is.
    Unknown,
}

impl Address {
    /// Reads the path of an address.
    #[must_use]
    pub fn parse(path: &str) -> Self {
        let path = path.strip_prefix('/').unwrap_or(path);
        let path = path.strip_suffix('/').unwrap_or(path);
        let parts: Vec<&str> = path.split('/').collect();
        let run = |id: &str| decoded(id).filter(|id| !id.is_empty());
        match parts[..] {
            [""] => Self::List,
            ["run", id] => run(id).map_or(Self::Unknown, Self::Run),
            ["run", id, "tables"] => run(id).map_or(Self::Unknown, Self::Tables),
            _ => Self::Unknown,
        }
    }

    /// The path of the address; that of the list for one there is not.
    #[must_use]
    pub fn path(&self) -> String {
        match self {
            Self::List | Self::Unknown => "/".to_owned(),
            Self::Run(id) => format!("/run/{}", encoded(id)),
            Self::Tables(id) => format!("/run/{}/tables", encoded(id)),
        }
    }
}

/// The moment a link shows. What it does not say is as usual.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Link {
    /// The time.
    pub t: Option<MissionTime>,
    /// Where the map is.
    pub camera: Option<Camera>,
    /// How the map looks.
    pub look: Look,
    /// What is picked.
    pub pick: Vec<ThingId>,
    /// What is chosen of the plugins' options. One that no option has is in it too
    /// ([`Choices::known`]).
    pub choices: Choices,
}

impl Link {
    /// Reads the query of an address, with or without its `?`. What cannot be read is left out,
    /// each part alone.
    #[must_use]
    pub fn parse(query: &str) -> Self {
        let mut link = Self::default();
        let (mut middle, mut wide_m) = (None, None);
        let query = query.strip_prefix('?').unwrap_or(query);
        for part in query.split('&') {
            let Some((key, value)) = part.split_once('=') else {
                continue;
            };
            let Some(value) = decoded(value) else {
                continue;
            };
            match key {
                "t" => link.t = time(&value).or(link.t),
                "at" => middle = place(&value).or(middle),
                "wide" => wide_m = number(&value).filter(|m| WIDE_M.contains(m)).or(wide_m),
                "look" => {
                    if value == "game" {
                        link.look = Look::Game;
                    }
                }
                "pick" => link.pick = things(&value).unwrap_or(link.pick),
                _ => {
                    if let Some((plugin, key)) = key.split_once('.') {
                        link.choices.insert(plugin, key, value);
                    }
                }
            }
        }
        link.camera = middle
            .zip(wide_m)
            .map(|(middle, wide_m)| Camera { middle, wide_m });
        link
    }

    /// The query of the address with its `?`, or nothing if all is as usual.
    #[must_use]
    pub fn query(&self) -> String {
        let mut parts = Vec::new();
        if let Some(t) = self.t {
            parts.push(format!("t={}", clock(t)));
        }
        if let Some(Camera { middle, wide_m }) = self.camera {
            let wide_m = wide_m.clamp(*WIDE_M.start(), *WIDE_M.end());
            // Adding 0 makes 0 of -0.
            let [east, north] = middle.map(|m| m.round() + 0.0);
            parts.push(format!("at={east:.0},{north:.0}&wide={wide_m:.0}"));
        }
        if self.look == Look::Game {
            parts.push("look=game".to_owned());
        }
        let picked = picked(&self.pick);
        if !picked.is_empty() {
            parts.push(format!("pick={picked}"));
        }
        for (plugin, key, value) in self.choices.iter() {
            parts.push(format!("{plugin}.{key}={}", encoded(value)));
        }
        if parts.is_empty() {
            return String::new();
        }
        format!("?{}", parts.join("&"))
    }
}

/// `h:mm:ss`, `mm:ss` or seconds.
fn time(text: &str) -> Option<MissionTime> {
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let mut seconds = 0_i64;
    for part in parts {
        let part: u32 = part.parse().ok()?;
        seconds = seconds.checked_mul(60)?.checked_add(part.into())?;
    }
    MissionTime::try_from(seconds.checked_mul(1000)?).ok()
}

fn place(text: &str) -> Option<[f64; 2]> {
    let (east, north) = text.split_once(',')?;
    let along = |text| number(text).filter(|m| m.abs() <= FARTHEST_M);
    Some([along(east)?, along(north)?])
}

fn number(text: &str) -> Option<f64> {
    text.parse().ok().filter(|n: &f64| n.is_finite())
}

/// Things as `group.1,2,man.7`: a number without a kind has that of the one before it.
fn things(text: &str) -> Option<Vec<ThingId>> {
    let mut kind = "";
    let mut all = Vec::new();
    for part in text.split(',') {
        let (own, number) = part.split_once('.').unwrap_or((kind, part));
        kind = own;
        let number = number.parse().ok()?;
        all.push(match kind {
            "man" => ThingId::Man(number),
            "vehicle" => ThingId::Vehicle(number),
            "group" => ThingId::Group(number),
            "cluster" => ThingId::Cluster(number),
            _ => return None,
        });
    }
    Some(all)
}

fn picked(all: &[ThingId]) -> String {
    let (mut out, mut last) = (Vec::new(), "");
    for thing in all {
        let (kind, number) = match thing {
            ThingId::Man(n) => ("man", n),
            ThingId::Vehicle(n) => ("vehicle", n),
            ThingId::Group(n) => ("group", n),
            ThingId::Cluster(n) => ("cluster", n),
            _ => continue,
        };
        out.push(if kind == last {
            number.to_string()
        } else {
            format!("{kind}.{number}")
        });
        last = kind;
    }
    out.join(",")
}

/// A text as a part of an address: all but letters, digits and `-._~` as `%` and two digits.
fn encoded(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte.into());
        } else {
            // Writing to a String cannot fail.
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// The text of a part of an address; none if it is no text.
fn decoded(part: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = part.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut digit = || char::from(bytes.next()?).to_digit(16);
            let (high, low) = (digit()?, digit()?);
            out.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}
