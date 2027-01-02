//! What to serve, and where.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use hotwash_server::UploadKey;

/// Only this machine sees it, unless told otherwise.
const ADDRESS: &str = "127.0.0.1:8080";

pub(crate) const USAGE: &str = "\
Serves recorded runs, their maps and the page to watch them.

usage: hotwash-view --runs <folder> --maps <folder> --page <folder> [--address <ip:port>]
                    [--upload-key <public key>]
       hotwash-view --health [--address <ip:port>]

  --runs <folder>      the finished runs, or HOTWASH_RUNS
  --maps <folder>      the baked maps, or HOTWASH_MAPS
  --page <folder>      the built page, or HOTWASH_PAGE
  --address <ip:port>  where to listen, or HOTWASH_ADDRESS; 127.0.0.1:8080 if not given
  --upload-key <key>   who may send runs and maps, a public key like ed25519:<base64>, or
                       HOTWASH_UPLOAD_KEY; nobody if not given
  --all-tables         serve the tables of plugins that this build does not know, too;
                       only for your own machine
  --health             ask the viewer that runs at the address whether it answers: ends with 0
                       if it does; needs no folders
  --help               show this";

/// Why the arguments cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// Something that must be known is neither an argument nor in the environment.
    #[error("{argument} or {variable} is missing; --help shows all")]
    Missing {
        argument: &'static str,
        variable: &'static str,
    },
    /// An argument stands without its value.
    #[error("{argument} needs a value")]
    NoValue { argument: &'static str },
    /// There is no such argument.
    #[error("there is no argument {argument:?}; --help shows all")]
    Unknown { argument: String },
    /// The upload key is none. It is not repeated, since somebody may have given the private one.
    #[error("the upload key is no public key like ed25519:<32 bytes in base64>")]
    UploadKey,
    /// This is no address to listen on.
    #[error("{address:?} is no address like 127.0.0.1:8080")]
    Address { address: String },
}

/// A setting that is an argument or a variable of the environment.
struct Named {
    argument: &'static str,
    variable: &'static str,
}

const fn named(argument: &'static str, variable: &'static str) -> Named {
    Named { argument, variable }
}

/// In the order in which [`Config::parse`] takes them.
const NAMED: [Named; 5] = [
    named("--runs", "HOTWASH_RUNS"),
    named("--maps", "HOTWASH_MAPS"),
    named("--page", "HOTWASH_PAGE"),
    named("--address", "HOTWASH_ADDRESS"),
    named("--upload-key", "HOTWASH_UPLOAD_KEY"),
];

/// What the arguments and the environment say.
struct Given {
    /// In the order of [`NAMED`].
    values: [Option<String>; NAMED.len()],
    all_tables: bool,
}

impl Given {
    /// An argument wins; an empty variable counts as none.
    fn read(
        args: impl IntoIterator<Item = String>,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        let mut values: [Option<String>; NAMED.len()] = Default::default();
        let mut all_tables = false;
        let mut args = args.into_iter();
        while let Some(argument) = args.next() {
            if argument == "--all-tables" {
                all_tables = true;
                continue;
            }
            let known = values.iter_mut().zip(&NAMED);
            let mut known = known.filter(|(_, named)| named.argument == argument);
            let Some((value, Named { argument, .. })) = known.next() else {
                return Err(ConfigError::Unknown { argument });
            };
            let next = args.next().ok_or(ConfigError::NoValue { argument })?;
            *value = Some(next);
        }
        for (value, named) in values.iter_mut().zip(&NAMED) {
            let from_env = || env(named.variable).filter(|value| !value.is_empty());
            *value = value.take().or_else(from_env);
        }
        Ok(Self { values, all_tables })
    }
}

fn parse_address(given: Option<String>) -> Result<SocketAddr, ConfigError> {
    let address = given.unwrap_or_else(|| ADDRESS.to_owned());
    address
        .parse()
        .map_err(|_| ConfigError::Address { address })
}

/// Where the viewer listens that is asked for its health. The folders may be missing.
pub(crate) fn address_to_ask(
    args: impl IntoIterator<Item = String>,
    env: impl Fn(&str) -> Option<String>,
) -> Result<SocketAddr, ConfigError> {
    let [_, _, _, address, _] = Given::read(args, env)?.values;
    parse_address(address)
}

/// What the program serves, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    runs: PathBuf,
    maps: PathBuf,
    page: PathBuf,
    address: SocketAddr,
    upload_key: Option<UploadKey>,
    all_tables: bool,
}

impl Config {
    /// Reads the arguments without the program's name, and the environment. An argument wins; an
    /// empty variable counts as none.
    ///
    /// # Errors
    /// [`ConfigError`] names what is missing or wrong.
    pub fn parse(
        args: impl IntoIterator<Item = String>,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        let Given { values, all_tables } = Given::read(args, env)?;
        let [runs, maps, page, address, upload_key] = values;
        let must = |value: Option<String>, Named { argument, variable }: &Named| {
            let missing = ConfigError::Missing { argument, variable };
            value.map(PathBuf::from).ok_or(missing)
        };
        let address = parse_address(address)?;
        let upload_key = upload_key.map(|key| key.parse().map_err(|_| ConfigError::UploadKey));
        Ok(Self {
            runs: must(runs, &NAMED[0])?,
            maps: must(maps, &NAMED[1])?,
            page: must(page, &NAMED[2])?,
            address,
            upload_key: upload_key.transpose()?,
            all_tables,
        })
    }

    /// The folder of the finished runs.
    #[must_use]
    pub fn runs(&self) -> &Path {
        &self.runs
    }

    /// The folder of the map packs.
    #[must_use]
    pub fn maps(&self) -> &Path {
        &self.maps
    }

    /// The folder of the built page.
    #[must_use]
    pub fn page(&self) -> &Path {
        &self.page
    }

    /// Where to listen.
    #[must_use]
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Who may send runs and maps; nobody without.
    #[must_use]
    pub fn upload_key(&self) -> Option<&UploadKey> {
        self.upload_key.as_ref()
    }

    /// Whether the tables of plugins that the build does not know are served, too.
    #[must_use]
    pub fn shows_all_tables(&self) -> bool {
        self.all_tables
    }
}
