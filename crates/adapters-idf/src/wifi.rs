//! The WiFi radio: either the hotspot of the board or the network of the home, never both.

use std::cmp::Reverse;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use esp_idf_svc::eventloop::{EspSubscription, EspSystemEventLoop, System};
use esp_idf_svc::hal::modem::WifiModemPeripheral;
use esp_idf_svc::ipv4::{Configuration as IpConfiguration, Mask, RouterConfiguration, Subnet};
use esp_idf_svc::netif::{EspNetif, IpEvent, NetifConfiguration, NetifStack};
use esp_idf_svc::sys::{ESP_ERR_INVALID_ARG, ESP_ERR_TIMEOUT, EspError};
use esp_idf_svc::wifi::{
    AccessPointConfiguration, AuthMethod, ClientConfiguration, Configuration, EspWifi, WifiDriver,
    WifiEvent,
};
use esp32_base_core::Network;
use esp32_base_core::setup::Problem;

use crate::radio::{join_again, limit_power};
use crate::store::{Hotspot, Settings};

/// How long to try to join a network.
const JOIN_TIME: Duration = Duration::from_secs(20);
/// Some routers reject a good password once in a while.
const REJECTIONS: u32 = 2;
/// The reasons of `wifi_err_reason_t` when the router does not answer, is gone, or is not found. With
/// others, such as those of Matter leaving a network to change it, nobody else should move the radio.
const NO_ANSWER: [u16; 3] = [2, 200, 201];
/// The reason when the network is there, but not with the security that the board asked for.
const OTHER_SECURITY: u16 = 210;

/// A network in range.
#[derive(Debug, Clone)]
pub struct Found {
    /// Its name, or SSID.
    pub name: String,
    /// Its strength, from 1 to 4.
    pub bars: u8,
    /// Whether it has no password.
    pub open: bool,
}

#[derive(Default)]
struct Link {
    /// Phones in the hotspot.
    guests: AtomicU16,
    /// Why the board is out of the network of the home, as ESP-IDF says it, or zero.
    lost: AtomicU16,
}

enum State {
    Idle,
    Joining {
        since: Instant,
        asked: bool,
        /// Whether it tries without a password.
        open: bool,
        rejections: u32,
        problem: Problem,
    },
    Online,
}

/// The radio.
#[expect(
    missing_debug_implementations,
    reason = "the driver of esp-idf-svc has none"
)]
pub struct Wifi {
    driver: EspWifi<'static>,
    link: Arc<Link>,
    state: State,
    power: u8,
    _events: EspSubscription<'static, System>,
}

impl Wifi {
    /// Prepares the radio, still off.
    ///
    /// # Errors
    ///
    /// If ESP-IDF cannot start it.
    pub fn new(
        modem: impl WifiModemPeripheral + 'static,
        events: EspSystemEventLoop,
        settings: &Settings,
    ) -> Result<Self, EspError> {
        let link = Arc::new(Link::default());
        let seen = link.clone();
        let subscription = events.subscribe::<WifiEvent<'_>, _>(move |event| match event {
            WifiEvent::ApStaConnected(_) => count(&seen.guests, |guests| guests.saturating_add(1)),
            WifiEvent::ApStaDisconnected(_) => {
                count(&seen.guests, |guests| guests.saturating_sub(1));
            }
            WifiEvent::StaDisconnected(event) => {
                seen.lost.store(event.reason().max(1), Ordering::Relaxed);
            }
            _ => {}
        })?;
        let address = IpConfiguration::Router(RouterConfiguration {
            subnet: Subnet {
                gateway: settings.hotspot.address,
                mask: Mask(24),
            },
            dhcp_enabled: true,
            // Phones ask the board for every name.
            dns: Some(settings.hotspot.address),
            secondary_dns: None,
        });
        let driver = EspWifi::wrap_all(
            // Without storage: `NetworkStore` keeps the network.
            WifiDriver::new(modem, events, None)?,
            EspNetif::new(NetifStack::Sta)?,
            EspNetif::new_with_conf(&NetifConfiguration {
                ip_configuration: Some(address),
                ..NetifConfiguration::wifi_default_router()
            })?,
        )?;
        Ok(Self {
            driver,
            link,
            state: State::Idle,
            power: settings.wifi_power,
            _events: subscription,
        })
    }

    /// Leaves the network of the home and creates the hotspot.
    ///
    /// # Errors
    ///
    /// If ESP-IDF rejects the name or the password.
    pub fn open_hotspot(&mut self, hotspot: &Hotspot) -> Result<(), EspError> {
        self.stop()?;
        self.link.guests.store(0, Ordering::Relaxed);
        let password = hotspot.password.as_deref();
        let access_point = AccessPointConfiguration {
            ssid: short(&hotspot.name)?,
            password: short(password.unwrap_or_default())?,
            auth_method: password.map_or(AuthMethod::None, |_| AuthMethod::WPA2Personal),
            max_connections: 4,
            ..AccessPointConfiguration::default()
        };
        // The client is there only to look for networks: it joins none.
        let client = ClientConfiguration {
            auth_method: AuthMethod::None,
            ..ClientConfiguration::default()
        };
        self.driver
            .set_configuration(&Configuration::Mixed(client, access_point))?;
        self.driver.start()?;
        limit_power(self.power)?;
        let asked = Instant::now();
        while !self.driver.is_started()? {
            if asked.elapsed() > Duration::from_secs(5) {
                return Err(EspError::from_infallible::<ESP_ERR_TIMEOUT>());
            }
            sleep(Duration::from_millis(20));
        }
        Ok(())
    }

    /// Whether a phone is in the hotspot.
    #[must_use]
    pub fn has_guests(&self) -> bool {
        self.link.guests.load(Ordering::Relaxed) > 0
    }

    /// Looks for networks, the strongest first. It takes a few seconds, and needs the hotspot open.
    ///
    /// # Errors
    ///
    /// If the radio is off.
    pub fn scan(&mut self) -> Result<Vec<Found>, EspError> {
        let mut points = self.driver.scan()?;
        points.sort_unstable_by_key(|point| Reverse(point.signal_strength));
        let mut networks: Vec<Found> = Vec::new();
        for point in &points {
            let name = point.ssid.as_str();
            // A home with several routers repeats the name. Hidden networks have none.
            if !name.is_empty() && networks.iter().all(|known| known.name != name) {
                networks.push(Found {
                    name: name.to_owned(),
                    bars: match point.signal_strength {
                        -60.. => 4,
                        -70..=-61 => 3,
                        -80..=-71 => 2,
                        _ => 1,
                    },
                    open: point.auth_method == Some(AuthMethod::None),
                });
            }
        }
        Ok(networks)
    }

    /// Closes the hotspot and starts to join a network. [`Wifi::poll`] says how it goes.
    ///
    /// # Errors
    ///
    /// If ESP-IDF rejects the name or the password.
    pub fn join(&mut self, network: &Network) -> Result<(), EspError> {
        self.stop()?;
        let open = network.password().is_empty();
        self.driver
            .set_configuration(&Configuration::Client(ClientConfiguration {
                ssid: short(network.name())?,
                password: short(network.password())?,
                // The least it accepts.
                auth_method: if open {
                    AuthMethod::None
                } else {
                    AuthMethod::WPA2Personal
                },
                ..ClientConfiguration::default()
            }))?;
        self.link.lost.store(0, Ordering::Relaxed);
        self.driver.start()?;
        limit_power(self.power)?;
        self.state = State::Joining {
            since: Instant::now(),
            asked: false,
            open,
            rejections: 0,
            problem: Problem::Other,
        };
        Ok(())
    }

    /// Whether the board joined the network, or could not, or lost it. `None` if nothing changed.
    ///
    /// # Errors
    ///
    /// If ESP-IDF fails.
    pub fn poll(&mut self) -> Result<Option<Result<(), Problem>>, EspError> {
        let result = match &mut self.state {
            State::Idle => return Ok(None),
            State::Online => match self.link.lost.swap(0, Ordering::Relaxed) {
                0 => return Ok(None),
                reason => Err(problem_of(reason)),
            },
            State::Joining {
                since,
                asked,
                open,
                rejections,
                problem,
            } => {
                let reason = self.link.lost.swap(0, Ordering::Relaxed);
                if reason != 0 {
                    log::info!("not in the network yet, reason {reason}");
                    *problem = if *open && reason == OTHER_SECURITY {
                        Problem::WrongPassword
                    } else {
                        problem_of(reason)
                    };
                    *asked = false;
                    // A single search often misses a network that is there.
                    if *problem == Problem::WrongPassword {
                        *rejections = rejections.saturating_add(1);
                    }
                }
                if self.driver.is_up()? {
                    Ok(())
                } else if *rejections >= REJECTIONS || since.elapsed() > JOIN_TIME {
                    Err(*problem)
                } else {
                    if !*asked && self.driver.is_started()? {
                        self.driver.connect()?;
                        *asked = true;
                    }
                    return Ok(None);
                }
            }
        };
        self.state = if result.is_ok() {
            State::Online
        } else {
            State::Idle
        };
        Ok(Some(result))
    }

    /// The address of the board in the network of the home.
    ///
    /// # Errors
    ///
    /// If ESP-IDF fails.
    pub fn address(&self) -> Result<std::net::Ipv4Addr, EspError> {
        Ok(self.driver.sta_netif().get_ip_info()?.ip)
    }

    /// Leaves any network and turns the radio off.
    ///
    /// # Errors
    ///
    /// If ESP-IDF fails.
    pub fn stop(&mut self) -> Result<(), EspError> {
        self.state = State::Idle;
        self.driver.stop()
    }
}

/// Follows whether the board is in the network of the home, while Matter moves the radio.
#[expect(
    missing_debug_implementations,
    reason = "the subscriptions of esp-idf-svc have none"
)]
pub struct HomeLink {
    online: Arc<AtomicBool>,
    _subscriptions: (
        EspSubscription<'static, System>,
        EspSubscription<'static, System>,
    ),
}

impl HomeLink {
    /// Starts to follow it, before the radio is on, and limits its power, in dBm.
    ///
    /// When the router does not answer, Matter waits until 15 seconds have passed. This tries again at once.
    ///
    /// # Errors
    ///
    /// If there is no memory.
    pub fn follow(events: &EspSystemEventLoop, power: u8) -> Result<Self, EspError> {
        let online = Arc::new(AtomicBool::new(false));
        let (joined, left) = (online.clone(), online.clone());
        let addresses = events.subscribe::<IpEvent<'_>, _>(move |event| {
            if matches!(event, IpEvent::DhcpIpAssigned(_)) {
                joined.store(true, Ordering::Relaxed);
            }
        })?;
        let radio = events.subscribe::<WifiEvent<'_>, _>(move |event| {
            if matches!(event, WifiEvent::StaStarted)
                && let Err(error) = limit_power(power)
            {
                log::warn!("could not limit the power: {error}");
            }
            let WifiEvent::StaDisconnected(event) = event else {
                return;
            };
            left.store(false, Ordering::Relaxed);
            log::info!("out of the network of the home, reason {}", event.reason());
            if NO_ANSWER.contains(&event.reason())
                && let Err(error) = join_again()
            {
                log::warn!("could not search again: {error}");
            }
        })?;
        Ok(Self {
            online,
            _subscriptions: (addresses, radio),
        })
    }

    /// The answer, to read it from another thread.
    #[must_use]
    pub fn online(&self) -> Arc<AtomicBool> {
        self.online.clone()
    }
}

fn count(guests: &AtomicU16, change: impl Fn(u16) -> u16) {
    // Only the event loop writes here, one event at a time.
    guests.store(change(guests.load(Ordering::Relaxed)), Ordering::Relaxed);
}

/// The reasons of `wifi_err_reason_t`.
fn problem_of(reason: u16) -> Problem {
    match reason {
        // The 4-way handshake fails when the two passwords are different.
        15 | 202 | 204 => Problem::WrongPassword,
        201 => Problem::NotFound,
        _ => Problem::Other,
    }
}

/// Copies a text to the fixed size that ESP-IDF uses.
fn short<T: for<'a> TryFrom<&'a str>>(text: &str) -> Result<T, EspError> {
    T::try_from(text)
        .ok()
        .ok_or_else(EspError::from_infallible::<ESP_ERR_INVALID_ARG>)
}
