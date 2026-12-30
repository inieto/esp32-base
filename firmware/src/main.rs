//! Reference firmware: the only place that knows the concrete adapters.
#![forbid(unsafe_code)]

use std::convert::Infallible;
use std::error::Error;
use std::thread::sleep;
use std::time::Duration;

use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::gpio::{Level, PinDriver, Pull};
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::hal::reset::restart;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp32_base_adapters_idf::setup::{Panel, Progress, Runner};
use esp32_base_adapters_idf::store::{NetworkStore, Settings};
use esp32_base_adapters_idf::wifi::Wifi;
use esp32_base_core::BuildInfo;
use esp32_base_core::setup::Setup;

#[cfg(esp32)]
const CHIP: &str = "esp32";
#[cfg(esp32c3)]
const CHIP: &str = "esp32c3";
#[cfg(esp32s3)]
const CHIP: &str = "esp32s3";

/// On a C3 mini board the LED hangs from 3.3 V, so a low level turns it on.
const LED_ON: Level = if cfg!(esp32c3) {
    Level::Low
} else {
    Level::High
};

fn main() {
    // Required once, so that the runtime patches of esp-idf-sys are linked.
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    let info = BuildInfo {
        name: env!("CARGO_PKG_NAME"),
        version: env!("CARGO_PKG_VERSION"),
        chip: CHIP,
    };
    log::info!("{info}");

    let Err(error) = run();
    log::error!("{error}. Restarting in 10 seconds");
    sleep(Duration::from_secs(10));
    restart()
}

fn run() -> Result<Infallible, Box<dyn Error>> {
    let settings =
        Settings::read().map_err(|error| format!("write it with tools/flash.sh: {error}"))?;
    let peripherals = Peripherals::take()?;
    #[cfg(esp32c3)]
    let (led, button) = (peripherals.pins.gpio8, peripherals.pins.gpio9);
    #[cfg(not(esp32c3))]
    let (led, button) = (peripherals.pins.gpio2, peripherals.pins.gpio0);
    let panel = Panel {
        led: PinDriver::output(led)?,
        led_on: LED_ON,
        button: PinDriver::input(button, Pull::Up)?,
    };
    let store = NetworkStore::open(EspDefaultNvsPartition::take()?)?;
    let wifi = Wifi::new(peripherals.modem, EspSystemEventLoop::take()?, &settings)?;
    let first = Setup::start(store.load()?.is_some());
    let mut runner = Runner::new(settings, store, wifi, panel, first)?;
    while runner.step()? != Progress::Forgotten {}
    runner.restart().map_err(Into::into)
}
