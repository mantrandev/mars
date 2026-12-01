use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const BEACON_PORT: u16 = 47821;
const BEACON_TAG: &str = "mars-nearby";
const BEACON_EVERY: Duration = Duration::from_secs(1);
const PEER_TTL: Duration = Duration::from_secs(4);
const MAX_WRONG_CODES: u32 = 5;
const CODE_HEADER: &str = "X-Mars-Code";

#[derive(Serialize, Deserialize)]
struct Beacon {
    tag: String,
    name: String,
    workspace: String,
    port: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    pub name: String,
    pub workspace: String,
    pub address: SocketAddr,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostEvent {
    Sent(String),
    Locked,
}

pub fn device_name() -> String {
    sysinfo::System::host_name().ok().map(|name| name.trim_end_matches(".local").to_string()).filter(|name| !name.is_empty()).unwrap_or_else(|| "Mars".into())
}

pub fn new_code() -> String {
    let bytes = uuid::Uuid::new_v4().into_bytes();
    format!("{:06}", u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % 1_000_000)
}

fn encode_beacon(name: &str, workspace: &str, port: u16) -> Vec<u8> {
    serde_json::to_vec(&Beacon { tag: BEACON_TAG.into(), name: name.into(), workspace: workspace.into(), port }).unwrap_or_default()
}

fn parse_beacon(bytes: &[u8], from: SocketAddr) -> Option<Peer> {
    let beacon: Beacon = serde_json::from_slice(bytes).ok()?;
    (beacon.tag == BEACON_TAG && beacon.port != 0).then(|| Peer { name: beacon.name, workspace: beacon.workspace, address: SocketAddr::new(from.ip(), beacon.port) })
}

pub struct Host {
    pub code: String,
    pub port: u16,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for handle in self.threads.drain(..) {
            let _ = handle.join();
        }
    }
}

pub fn host(name: String, workspace: String, payload: String, events: Sender<HostEvent>) -> Result<Host, String> {
    let server = tiny_http::Server::http((Ipv4Addr::UNSPECIFIED, 0)).map_err(|error| format!("Cannot start sharing: {error}"))?;
    let port = server.server_addr().to_ip().map(|address| address.port()).ok_or("Cannot start sharing: no port")?;
    let code = new_code();
    let stop = Arc::new(AtomicBool::new(false));
    let locked = Arc::new(AtomicBool::new(false));

    let (server_stop, server_locked, server_code) = (stop.clone(), locked.clone(), code.clone());
    let serve = std::thread::spawn(move || {
        let mut wrong = 0;
        while !server_stop.load(Ordering::SeqCst) {
            let Ok(Some(incoming)) = server.recv_timeout(Duration::from_millis(200)) else {
                continue;
            };
            let given = incoming.headers().iter().find(|header| header.field.equiv(CODE_HEADER)).map(|header| header.value.as_str().to_string());
            let from = incoming.remote_addr().map(|address| address.ip().to_string()).unwrap_or_default();
            if incoming.url() != "/share" {
                let _ = incoming.respond(tiny_http::Response::empty(404));
            } else if server_locked.load(Ordering::SeqCst) {
                let _ = incoming.respond(tiny_http::Response::empty(423));
            } else if given.as_deref() == Some(server_code.as_str()) {
                let _ = incoming.respond(tiny_http::Response::from_string(payload.clone()));
                let _ = events.send(HostEvent::Sent(from));
            } else {
                wrong += 1;
                let _ = incoming.respond(tiny_http::Response::empty(403));
                if wrong >= MAX_WRONG_CODES {
                    server_locked.store(true, Ordering::SeqCst);
                    let _ = events.send(HostEvent::Locked);
                }
            }
        }
    });

    let (beacon_stop, beacon_locked) = (stop.clone(), locked.clone());
    let beacon = encode_beacon(&name, &workspace, port);
    let announce = std::thread::spawn(move || {
        let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else {
            return;
        };
        let _ = socket.set_broadcast(true);
        let mut last: Option<Instant> = None;
        while !beacon_stop.load(Ordering::SeqCst) && !beacon_locked.load(Ordering::SeqCst) {
            if last.is_none_or(|sent| sent.elapsed() >= BEACON_EVERY) {
                let _ = socket.send_to(&beacon, (Ipv4Addr::BROADCAST, BEACON_PORT));
                let _ = socket.send_to(&beacon, (Ipv4Addr::LOCALHOST, BEACON_PORT));
                last = Some(Instant::now());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });

    Ok(Host { code, port, stop, threads: vec![serve, announce] })
}

pub struct Scanner {
    stop: Arc<AtomicBool>,
    seen: Arc<Mutex<Vec<(Peer, Instant)>>>,
    handle: Option<JoinHandle<()>>,
}

impl Scanner {
    pub fn peers(&self) -> Vec<Peer> {
        let Ok(mut seen) = self.seen.lock() else {
            return Vec::new();
        };
        seen.retain(|(_, at)| at.elapsed() < PEER_TTL);
        seen.iter().map(|(peer, _)| peer.clone()).collect()
    }
}

impl Drop for Scanner {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

pub fn scan() -> Result<Scanner, String> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, BEACON_PORT)).map_err(|error| format!("Cannot look for nearby devices on port {BEACON_PORT}: {error}"))?;
    socket.set_read_timeout(Some(Duration::from_millis(200))).map_err(|error| error.to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let seen: Arc<Mutex<Vec<(Peer, Instant)>>> = Arc::new(Mutex::new(Vec::new()));
    let (thread_stop, thread_seen) = (stop.clone(), seen.clone());
    let handle = std::thread::spawn(move || {
        let mut buffer = [0u8; 1024];
        while !thread_stop.load(Ordering::SeqCst) {
            let Ok((size, from)) = socket.recv_from(&mut buffer) else {
                continue;
            };
            let Some(peer) = parse_beacon(&buffer[..size], from) else {
                continue;
            };
            let Ok(mut seen) = thread_seen.lock() else {
                continue;
            };
            let loopback = peer.address.ip().is_loopback();
            if let Some(existing) = seen.iter_mut().find(|(known, _)| known.name == peer.name && known.address.port() == peer.address.port()) {
                if !loopback {
                    existing.0 = peer;
                }
                existing.1 = Instant::now();
            } else {
                seen.push((peer, Instant::now()));
            }
        }
    });
    Ok(Scanner { stop, seen, handle: Some(handle) })
}

pub fn fetch(client: &reqwest::blocking::Client, address: SocketAddr, code: &str) -> Result<String, String> {
    let response = client
        .get(format!("http://{address}/share"))
        .header(CODE_HEADER, code.trim())
        .timeout(Duration::from_secs(30))
        .send()
        .map_err(|_| "Cannot reach that device. It may have stopped sharing.".to_string())?;
    match response.status().as_u16() {
        200 => response.text().map_err(|error| error.to_string()),
        403 => Err("Wrong code".into()),
        423 => Err("That device stopped sharing after too many wrong codes".into()),
        status => Err(format!("The device answered {status}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn codes_have_six_digits() {
        for _ in 0..50 {
            let code = new_code();
            assert_eq!(code.len(), 6);
            assert!(code.chars().all(|char| char.is_ascii_digit()));
        }
    }

    #[test]
    fn reads_a_beacon_with_the_sender_address() {
        let from: SocketAddr = "192.168.1.20:5000".parse().unwrap();
        let peer = parse_beacon(&encode_beacon("studio", "Shop", 61000), from).unwrap();
        assert_eq!(peer, Peer { name: "studio".into(), workspace: "Shop".into(), address: "192.168.1.20:61000".parse().unwrap() });
        assert!(parse_beacon(b"{\"tag\":\"other\",\"name\":\"x\",\"workspace\":\"y\",\"port\":1}", from).is_none());
        assert!(parse_beacon(b"not json", from).is_none());
    }

    #[test]
    fn sends_the_payload_only_for_the_right_code() {
        let (sender, events) = channel();
        let shared = host("studio".into(), "Shop".into(), "{\"mars\":1}".into(), sender).unwrap();
        let address: SocketAddr = (Ipv4Addr::LOCALHOST, shared.port).into();
        let client = reqwest::blocking::Client::new();

        assert_eq!(fetch(&client, address, "bad").unwrap_err(), "Wrong code");
        assert_eq!(fetch(&client, address, &shared.code).unwrap(), "{\"mars\":1}");
        assert_eq!(events.recv_timeout(Duration::from_secs(2)).unwrap(), HostEvent::Sent("127.0.0.1".into()));
    }

    #[test]
    fn stops_sharing_after_too_many_wrong_codes() {
        let (sender, events) = channel();
        let shared = host("studio".into(), "Shop".into(), "{}".into(), sender).unwrap();
        let address: SocketAddr = (Ipv4Addr::LOCALHOST, shared.port).into();
        let client = reqwest::blocking::Client::new();
        for _ in 0..MAX_WRONG_CODES {
            assert_eq!(fetch(&client, address, "000000x").unwrap_err(), "Wrong code");
        }
        assert_eq!(events.recv_timeout(Duration::from_secs(2)).unwrap(), HostEvent::Locked);
        assert!(fetch(&client, address, &shared.code).unwrap_err().contains("stopped sharing"));
    }
}
