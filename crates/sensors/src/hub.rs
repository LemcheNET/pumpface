use crate::Values;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::{Duration, Instant},
};

/// Where OpenLinkHub listens.
pub const HUB_ADDRESS: SocketAddr =
    SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 27003);

const MAX_ANSWER: u64 = 4 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_millis(1500);
const INTERVAL: Duration = Duration::from_secs(2);
/// Older readings are dropped, so that the panel never shows a pump speed that is no longer true.
const MAX_AGE: Duration = Duration::from_secs(10);

/// Asks OpenLinkHub for its readings in a thread of its own, so that a slow answer never delays
/// the panel.
pub struct HubReader {
    latest: Arc<Mutex<Option<(Instant, Values)>>>,
}

impl HubReader {
    /// Starts asking. The thread ends when the reader is dropped.
    pub fn start(address: SocketAddr) -> Self {
        let latest = Arc::new(Mutex::new(None));
        let shared = Arc::downgrade(&latest);
        thread::spawn(move || {
            loop {
                let values = fetch(address).ok().and_then(|answer| parse(&answer));
                let Some(latest) = shared.upgrade() else { return };
                if let Some(values) = values {
                    *latest.lock().unwrap_or_else(PoisonError::into_inner) =
                        Some((Instant::now(), values));
                }
                drop(latest);
                thread::sleep(INTERVAL);
            }
        });
        Self { latest }
    }

    /// The last readings, unless they are too old.
    pub fn latest(&self) -> Values {
        match &*self.latest.lock().unwrap_or_else(PoisonError::into_inner) {
            Some((when, values)) if when.elapsed() < MAX_AGE => values.clone(),
            _ => Values::new(),
        }
    }
}

/// A plain HTTP/1.0 request, which the server answers in one piece and then closes.
fn fetch(address: SocketAddr) -> io::Result<Vec<u8>> {
    let mut stream = TcpStream::connect_timeout(&address, TIMEOUT)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    stream.write_all(b"GET /api/devices/ HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
    let mut answer = Vec::new();
    stream.take(MAX_ANSWER).read_to_end(&mut answer)?;
    let end = answer.windows(4).position(|w| w == b"\r\n\r\n");
    let status = answer.split(|b| *b == b' ').nth(1);
    match end {
        Some(end) if status == Some(b"200") => Ok(answer.split_off(end + 4)),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}

#[derive(Deserialize)]
struct Answer {
    devices: BTreeMap<String, Device>,
}

#[derive(Deserialize)]
struct Device {
    #[serde(rename = "GetDevice")]
    detail: Option<Detail>,
}

#[derive(Deserialize)]
struct Detail {
    devices: Option<BTreeMap<String, Channel>>,
}

#[derive(Deserialize)]
struct Channel {
    /// Set for the pump of a liquid cooler.
    #[serde(default, rename = "AIO")]
    cooler: bool,
    #[serde(default)]
    rpm: f64,
    #[serde(default)]
    temperature: f64,
}

/// The readings in an answer from `/api/devices/`, or nothing if it is not such an answer.
pub fn parse(answer: &[u8]) -> Option<Values> {
    let answer: Answer = serde_json::from_slice(answer).ok()?;
    let mut channels = answer
        .devices
        .into_values()
        .filter_map(|d| d.detail?.devices)
        .flat_map(BTreeMap::into_values);
    let mut values = Values::new();
    if let Some(pump) = channels.find(|c| c.cooler) {
        // A stopped pump is worth showing; a coolant of exactly 0 °C is a missing reading.
        values.insert("pump.speed".to_owned(), pump.rpm);
        if pump.temperature > 0.0 {
            values.insert("coolant.temperature".to_owned(), pump.temperature);
        }
    }
    Some(values)
}
