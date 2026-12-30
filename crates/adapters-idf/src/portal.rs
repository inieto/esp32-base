//! The setup page that the board serves in its hotspot. Phones open it on their own.

use std::fmt::Write as _;
use std::net::{Ipv4Addr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{Builder, JoinHandle};
use std::time::Duration;

use esp_idf_svc::http::Method;
use esp_idf_svc::http::server::{Configuration, EspHttpServer};
use esp_idf_svc::io::{EspIOError, Write as _};
use esp32_base_core::captive_dns::{MAX_ANSWER, answer};
use esp32_base_core::setup::Problem;
use esp32_base_core::{JsonText, Network};

use crate::wifi::Found;

const PAGE: &str = include_str!("portal.html");
/// Longer than any network and password, with every character escaped.
const MAX_FORM: usize = 400;

/// What the page shows.
#[derive(Debug, Default)]
pub struct Status {
    /// What the board is.
    pub model: String,
    /// The digits to add the board to an app, if it has Matter.
    pub pairing_code: Option<String>,
    /// The networks in range.
    pub networks: Vec<Found>,
    /// The last network tried, and what went wrong.
    pub failed: Option<(String, Problem)>,
}

impl Status {
    /// Whether a network in range needs a password and has none.
    fn lacks_password(&self, network: &Network) -> bool {
        network.password().is_empty()
            && self
                .networks
                .iter()
                .any(|found| found.name == network.name() && !found.open)
    }

    fn to_json(&self) -> String {
        let mut json = format!("{{\"model\":{},\"networks\":[", JsonText(&self.model));
        for (index, network) in self.networks.iter().enumerate() {
            let comma = if index == 0 { "" } else { "," };
            let (name, bars, open) = (JsonText(&network.name), network.bars, network.open);
            // Writing to a `String` cannot fail.
            write!(
                json,
                "{comma}{{\"name\":{name},\"bars\":{bars},\"open\":{open}}}"
            )
            .unwrap_or_default();
        }
        json.push(']');
        if let Some((name, problem)) = &self.failed {
            let problem = match problem {
                Problem::WrongPassword => "password",
                Problem::NotFound => "missing",
                Problem::Other => "other",
            };
            let name = JsonText(name);
            write!(
                json,
                ",\"failed\":{{\"name\":{name},\"problem\":\"{problem}\"}}"
            )
            .unwrap_or_default();
        }
        if let Some(code) = &self.pairing_code {
            write!(json, ",\"code\":{}", JsonText(code)).unwrap_or_default();
        }
        json.push('}');
        json
    }
}

/// What someone asked for in the page.
#[derive(Debug)]
pub enum Request {
    /// Join this network.
    Join(Network),
    /// Look for networks again.
    Scan,
}

/// The page is there while this exists.
#[expect(
    missing_debug_implementations,
    reason = "the web server of esp-idf-svc has none"
)]
pub struct Portal {
    _server: EspHttpServer<'static>,
    _names: Names,
}

impl Portal {
    /// Starts the web server and the one that sends every name to it.
    ///
    /// # Errors
    ///
    /// If there is no memory for them.
    pub fn open(
        address: Ipv4Addr,
        status: &Arc<Mutex<Status>>,
        requests: &Sender<Request>,
    ) -> Result<Self, EspIOError> {
        let mut server = EspHttpServer::new(&Configuration {
            uri_match_wildcard: true,
            ..Configuration::default()
        })?;
        server.fn_handler("/", Method::Get, |request| {
            let headers = [("Content-Type", "text/html; charset=utf-8"), NO_STORE];
            request
                .into_response(200, None, &headers)?
                .write_all(PAGE.as_bytes())
        })?;
        let shown = status.clone();
        server.fn_handler("/status", Method::Get, move |request| {
            let json = shown
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .to_json();
            let headers = [("Content-Type", "application/json"), NO_STORE];
            request
                .into_response(200, None, &headers)?
                .write_all(json.as_bytes())
        })?;
        let sender = requests.clone();
        server.fn_handler::<EspIOError, _>("/scan", Method::Post, move |request| {
            let accepted = is_ours(request.header(OURS)) && sender.send(Request::Scan).is_ok();
            request.into_status_response(if accepted { 202 } else { 403 })?;
            Ok(())
        })?;
        let (sender, shown) = (requests.clone(), status.clone());
        server.fn_handler::<EspIOError, _>("/network", Method::Post, move |mut request| {
            if !is_ours(request.header(OURS)) {
                request.into_status_response(403)?;
                return Ok(());
            }
            let mut form = Vec::new();
            let mut buffer = [0; 128];
            loop {
                let read = request.read(&mut buffer)?;
                form.extend_from_slice(buffer.get(..read).unwrap_or_default());
                if read == 0 || form.len() > MAX_FORM {
                    break;
                }
            }
            let network = std::str::from_utf8(&form)
                .ok()
                .filter(|form| form.len() <= MAX_FORM)
                .and_then(|form| Network::from_form(form).ok());
            let network = {
                let mut status = shown.lock().unwrap_or_else(PoisonError::into_inner);
                // The page waits for the result of this one.
                status.failed = None;
                network.filter(|network| !status.lacks_password(network))
            };
            let accepted =
                network.is_some_and(|network| sender.send(Request::Join(network)).is_ok());
            request.into_status_response(if accepted { 202 } else { 400 })?;
            Ok(())
        })?;
        // Phones ask for a page they know. An unexpected answer makes them show this one.
        let home = format!("http://{address}/");
        server.fn_handler::<EspIOError, _>("/*", Method::Get, move |request| {
            request.into_response(302, None, &[("Location", &home), NO_STORE])?;
            Ok(())
        })?;
        Ok(Self {
            _server: server,
            _names: Names::start(address)?,
        })
    }
}

const NO_STORE: (&str, &str) = ("Cache-Control", "no-store");
/// The page sends it, and the pages of other sites are not allowed to.
const OURS: &str = "X-Setup";

fn is_ours(header: Option<&str>) -> bool {
    header == Some("1")
}

/// A DNS server that gives the address of the board for every name.
struct Names {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Names {
    fn start(address: Ipv4Addr) -> Result<Self, EspIOError> {
        let start = || {
            let socket = UdpSocket::bind((address, 53))?;
            socket.set_read_timeout(Some(Duration::from_millis(300)))?;
            let stop = Arc::new(AtomicBool::new(false));
            let stopped = stop.clone();
            let thread = Builder::new().stack_size(5 * 1024).spawn(move || {
                let mut question = [0; MAX_ANSWER];
                let mut buffer = [0; MAX_ANSWER];
                while !stopped.load(Ordering::Relaxed) {
                    // It ends every 300 ms, to look at `stop`.
                    let Ok((length, phone)) = socket.recv_from(&mut question) else {
                        continue;
                    };
                    let question = question.get(..length).unwrap_or_default();
                    let length = answer(question, address.octets(), &mut buffer);
                    if let Some(answer) = length.and_then(|length| buffer.get(..length))
                        && let Err(error) = socket.send_to(answer, phone)
                    {
                        log::warn!("no answer to a phone: {error}");
                    }
                }
            })?;
            Ok::<_, std::io::Error>(Self {
                stop,
                thread: Some(thread),
            })
        };
        start().map_err(|error| {
            log::error!("the names of the setup page: {error}");
            EspIOError::from(esp_idf_svc::sys::EspError::from_infallible::<
                { esp_idf_svc::sys::ESP_FAIL },
            >())
        })
    }
}

impl Drop for Names {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::error!("the names of the setup page ended in a panic");
        }
    }
}
