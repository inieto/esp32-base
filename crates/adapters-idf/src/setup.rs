//! Gets the board into the WiFi of a home. [`Setup`] decides, and this does it.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use esp_idf_svc::hal::gpio::{Input, Level, Output, PinDriver};
use esp_idf_svc::hal::reset::restart;
use esp_idf_svc::io::EspIOError;
use esp_idf_svc::sys::{ESP_ERR_INVALID_STATE, EspError};
use esp32_base_core::Network;
use esp32_base_core::setup::{Action, Event, Problem, Setup};

use crate::portal::{Portal, Request, Status};
use crate::store::{NetworkStore, Settings};
use crate::wifi::Wifi;

const ROUND: Duration = Duration::from_millis(100);
/// How long to hold the button to forget the home.
const HOLD_ROUNDS: u32 = 50;

/// What the board shows and listens to while it is set up.
#[expect(
    missing_debug_implementations,
    reason = "the pins of esp-idf-svc have none"
)]
pub struct Panel {
    /// Steady in the network of the home, slow with the hotspot, and fast while joining.
    pub led: PinDriver<'static, Output>,
    /// The level that turns the LED on.
    pub led_on: Level,
    /// Low while someone holds it.
    pub button: PinDriver<'static, Input>,
}

/// How the setup goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// Not in the network of the home.
    Offline,
    /// In the network of the home.
    Online,
    /// Someone held the button, and the network is no longer saved. Erase what else belongs to the
    /// home, and then call [`Runner::restart`].
    Forgotten,
}

/// The WiFi of the board and its setup page.
#[expect(
    missing_debug_implementations,
    reason = "the drivers of esp-idf-svc have none"
)]
pub struct Runner {
    settings: Settings,
    store: NetworkStore,
    wifi: Wifi,
    panel: Panel,
    setup: Setup,
    status: Arc<Mutex<Status>>,
    sender: Sender<Request>,
    requests: Receiver<Request>,
    portal: Option<Portal>,
    /// What someone chose in the page, until it works.
    chosen: Option<Network>,
    held: u32,
    round: u32,
    before: Instant,
}

impl Runner {
    /// Starts with what [`Setup::start`] or [`Setup::rescue`] say.
    ///
    /// # Errors
    ///
    /// If ESP-IDF fails.
    pub fn new(
        settings: Settings,
        store: NetworkStore,
        wifi: Wifi,
        panel: Panel,
        (setup, first): (Setup, Action),
    ) -> Result<Self, EspIOError> {
        let status = Status {
            model: settings.model.clone(),
            ..Status::default()
        };
        let (sender, requests) = channel();
        let mut runner = Self {
            settings,
            store,
            wifi,
            panel,
            setup,
            status: Arc::new(Mutex::new(status)),
            sender,
            requests,
            portal: None,
            chosen: None,
            held: 0,
            round: 0,
            before: Instant::now(),
        };
        runner.act(first)?;
        Ok(runner)
    }

    /// Goes on for a tenth of a second, or for a few seconds if it has to look for networks.
    ///
    /// # Errors
    ///
    /// If ESP-IDF fails.
    pub fn step(&mut self) -> Result<Progress, EspIOError> {
        sleep(ROUND);
        self.round = self.round.wrapping_add(1);
        let on = if self.setup.is_online() {
            true
        } else if self.portal.is_some() {
            self.round % 10 < 5
        } else {
            self.round.is_multiple_of(2)
        };
        self.light(on)?;

        self.held = if self.panel.button.is_low() {
            self.held.saturating_add(1)
        } else {
            0
        };
        let tick = Event::Tick {
            elapsed: self.before.elapsed(),
            guests: self.wifi.has_guests(),
        };
        self.before = Instant::now();
        let event = if self.held >= HOLD_ROUNDS {
            Some(Event::ButtonHeld)
        } else {
            self.poll()?
        };
        for event in [Some(tick), event].into_iter().flatten() {
            if event != tick {
                log::info!("setup: {event:?}");
            }
            if let Some(action) = self.setup.handle(event) {
                self.act(action)?;
                if action == Action::Forget {
                    return Ok(Progress::Forgotten);
                }
            }
        }
        Ok(if self.setup.is_online() {
            Progress::Online
        } else {
            Progress::Offline
        })
    }

    /// Restarts the board, once nobody holds the button: the chip would wait for a new program.
    ///
    /// # Errors
    ///
    /// If ESP-IDF fails.
    pub fn restart(&mut self) -> Result<std::convert::Infallible, EspIOError> {
        let mut on = false;
        while self.panel.button.is_low() {
            self.light(on)?;
            on = !on;
            sleep(ROUND);
        }
        // The router has to know, or it can be slow to let the board in again.
        self.wifi.stop()?;
        sleep(ROUND);
        restart()
    }

    fn light(&mut self, on: bool) -> Result<(), EspError> {
        let level = self.panel.led_on;
        self.panel.led.set_level(if on { level } else { !level })
    }

    /// What happened in the radio or in the page.
    fn poll(&mut self) -> Result<Option<Event>, EspIOError> {
        if let Some(result) = self.wifi.poll()? {
            return Ok(Some(result.map_or_else(Event::Failed, |()| Event::Joined)));
        }
        match self.requests.try_recv() {
            Ok(Request::Join(network)) => {
                self.chosen = Some(network);
                return Ok(Some(Event::Chosen));
            }
            Ok(Request::Scan) if self.portal.is_some() => {
                let networks = self.wifi.scan()?;
                self.status().networks = networks;
            }
            _ => {}
        }
        Ok(None)
    }

    fn act(&mut self, action: Action) -> Result<(), EspIOError> {
        log::info!("setup: {action:?}");
        let nothing = EspError::from_infallible::<ESP_ERR_INVALID_STATE>;
        match action {
            Action::OpenHotspot => self.open_hotspot(self.setup.problem())?,
            Action::JoinChosen => {
                let network = self.chosen.clone().ok_or_else(nothing)?;
                self.join(&network)?;
            }
            Action::JoinSaved => {
                let network = self.store.load()?.ok_or_else(nothing)?;
                self.join(&network)?;
            }
            Action::SaveChosen => {
                let network = self.chosen.take().ok_or_else(nothing)?;
                self.store.save(&network)?;
            }
            Action::Forget => self.store.forget()?,
        }
        Ok(())
    }

    fn open_hotspot(&mut self, problem: Option<Problem>) -> Result<(), EspIOError> {
        self.wifi.open_hotspot(&self.settings.hotspot)?;
        let networks = self.wifi.scan()?;
        let saved = self.store.load()?;
        // A board with a saved network is probably in an app already.
        let is_new = saved.is_none();
        let tried = self.chosen.take().or(saved);
        {
            let mut status = self.status();
            status.networks = networks;
            status.pairing_code = self.settings.pairing_code.clone().filter(|_| is_new);
            status.failed = tried.map(|network| network.name().to_owned()).zip(problem);
        }
        let address = self.settings.hotspot.address;
        self.portal = Some(Portal::open(address, &self.status, &self.sender)?);
        Ok(())
    }

    fn join(&mut self, network: &Network) -> Result<(), EspError> {
        if let Some(portal) = self.portal.take() {
            // The page needs a moment to get its answer.
            sleep(Duration::from_secs(1));
            drop(portal);
        }
        self.wifi.join(network)
    }

    fn status(&self) -> MutexGuard<'_, Status> {
        self.status.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
