//! Whether the viewer at an address answers. A container asks this: there is nothing else in it that
//! could.

use std::io::{self, Read as _, Write as _};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use crate::RunError;

/// How long the whole question may take.
const PATIENCE: Duration = Duration::from_secs(3);
/// More than the first line of a reply has.
const LINE: usize = 256;

/// Asks for the page. An error says why the viewer there is not well.
pub(crate) fn ask(address: SocketAddr) -> Result<(), RunError> {
    let unhealthy = |why: String| RunError::Unhealthy { address, why };
    let line = first_line(reachable(address)).map_err(|why| unhealthy(why.to_string()))?;
    if line.split(' ').nth(1) == Some("200") {
        Ok(())
    } else {
        Err(unhealthy(format!("it says {line:?}")))
    }
}

/// A viewer that listens on every address is asked on this machine.
fn reachable(mut address: SocketAddr) -> SocketAddr {
    if address.ip().is_unspecified() {
        address.set_ip(match address.ip() {
            IpAddr::V4(_) => Ipv4Addr::LOCALHOST.into(),
            IpAddr::V6(_) => Ipv6Addr::LOCALHOST.into(),
        });
    }
    address
}

/// The first line of the reply to a request for the page.
fn first_line(address: SocketAddr) -> io::Result<String> {
    let end = Instant::now() + PATIENCE;
    // Each wait gets what is left: who sends a byte now and then is no better than who is silent.
    let left = || {
        let left = end.saturating_duration_since(Instant::now());
        let late = || io::Error::new(io::ErrorKind::TimedOut, "no answer in time");
        (!left.is_zero()).then_some(left).ok_or_else(late)
    };
    let mut stream = TcpStream::connect_timeout(&address, left()?)?;
    stream.set_write_timeout(Some(left()?))?;
    let request = format!("HEAD / HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes())?;
    let mut line = Vec::new();
    let mut piece = [0; LINE];
    while !line.contains(&b'\n') && line.len() < LINE {
        stream.set_read_timeout(Some(left()?))?;
        let read = stream.read(&mut piece)?;
        if read == 0 {
            break;
        }
        line.extend_from_slice(&piece[..read]);
    }
    let line = String::from_utf8_lossy(&line);
    Ok(line.lines().next().unwrap_or_default().to_owned())
}
