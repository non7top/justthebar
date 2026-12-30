//! Asks a Throne on this machine for its status over its remote API, on a thread of its own:
//! connecting to a closed port takes seconds on Windows.
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::{Mutex, Once};
use std::time::Duration;

use jtb_core::config::ThroneConfig;
use jtb_core::throne::{self, Session, Status, RANDOM_LEN};

const POLL: Duration = Duration::from_secs(2);
const TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Default)]
struct Shared {
    config: ThroneConfig,
    status: Option<Status>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static THREAD: Once = Once::new();

fn shared<T>(with: impl FnOnce(&mut Shared) -> T) -> T {
    let mut guard = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    with(guard.get_or_insert_with(Shared::default))
}

/// Takes the key and port from the config; without a key nothing is asked.
pub fn configure(config: &ThroneConfig) {
    shared(|s| {
        if s.config != *config {
            s.status = None;
            s.config = config.clone();
        }
    });
    if config.key.is_empty() {
        return;
    }
    if throne::decode_key(&config.key).is_none() {
        crate::log("throne: the key in the config is not a Throne API key");
        return;
    }
    THREAD.call_once(|| {
        std::thread::spawn(poll);
    });
}

/// The last status read; none while Throne does not answer.
pub fn status() -> Option<Status> {
    shared(|s| s.status.clone())
}

fn poll() {
    loop {
        let config = shared(|s| s.config.clone());
        let status = throne::decode_key(&config.key).and_then(|key| ask(&key, config.port).ok());
        shared(|s| {
            if s.config == config {
                if s.status != status {
                    describe(status.as_ref());
                }
                s.status = status;
            }
        });
        std::thread::sleep(POLL);
    }
}

/// Logs what the widget's words are based on, without any names.
fn describe(status: Option<&Status>) {
    let Some(s) = status else {
        crate::log("throne: no answer");
        return;
    };
    crate::log(&format!(
        "throne: {} profile={:?} tun={} system_proxy={} default_outbound={:?} endpoints={}",
        s.state,
        s.profile_type,
        s.tun,
        s.system_proxy,
        s.routing.as_ref().and_then(|r| r.default_outbound),
        s.routing.as_ref().map_or(0, |r| r.endpoints.len())
    ));
}

fn ask(key: &[u8; throne::KEY_LEN], port: u16) -> std::io::Result<Status> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&address, TIMEOUT)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let mut server = [0; RANDOM_LEN];
    stream.read_exact(&mut server)?;
    let mut client = [0; RANDOM_LEN];
    getrandom::getrandom(&mut client).map_err(|e| bad(&e.to_string()))?;
    let (mut session, hello) = Session::new(key, &server, &client);
    stream.write_all(&hello)?;
    let plain = exchange(&mut stream, &mut session, throne::STATUS_REQUEST)?;
    let mut status = throne::parse_status(&plain).ok_or_else(|| bad("status"))?;
    if let Some(id) = status.route.filter(|_| status.state != "idle") {
        // Without it the status still stands.
        status.routing = exchange(&mut stream, &mut session, &throne::route_request(id))
            .ok()
            .and_then(|plain| throne::parse_route(&plain));
    }
    if let Some(routing) = status.routing.as_mut() {
        for &id in &routing.endpoints {
            let name = exchange(&mut stream, &mut session, &throne::profile_request(id))
                .ok()
                .and_then(|plain| throne::parse_profile_name(&plain));
            routing.endpoint_names.extend(name);
        }
    }
    Ok(status)
}

fn bad(what: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, what.to_string())
}

fn exchange(
    stream: &mut TcpStream,
    session: &mut Session,
    request: &str,
) -> std::io::Result<Vec<u8>> {
    let request = session
        .seal(request.as_bytes())
        .ok_or_else(|| bad("seal"))?;
    stream.write_all(&request)?;
    let mut header = [0; 4];
    stream.read_exact(&mut header)?;
    let mut body = vec![0; Session::body_len(header).ok_or_else(|| bad("length"))?];
    stream.read_exact(&mut body)?;
    session.open(header, &body).ok_or_else(|| bad("tag"))
}
