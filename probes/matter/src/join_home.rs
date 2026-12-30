//! Gets the light into the WiFi of the home, before Matter starts.

use std::convert::Infallible;

use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::gpio::{PinDriver, Pull};
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::nvs::{EspDefaultNvsPartition, EspNvs};
use esp32_base_adapters_idf::setup::{Panel, Progress, Runner};
use esp32_base_adapters_idf::store::{NetworkStore, Settings};
use esp32_base_adapters_idf::wifi::Wifi;
use esp32_base_core::setup::Setup;

use crate::Led;

/// Where `rs-matter-espidf` keeps the homes of the light.
const MATTER_NAMESPACE: &str = "esp-idf-matter";

/// It ends with a restart: Matter needs the radio, and all the memory it can get.
pub(crate) fn run(
    events: EspSystemEventLoop,
    nvs: EspDefaultNvsPartition,
    store: NetworkStore,
) -> Result<Infallible, anyhow::Error> {
    let settings = Settings::read()?;
    let peripherals = Peripherals::take()?;
    let (led, button) = board_pins!(peripherals);
    let panel = Panel {
        led: PinDriver::output(led)?,
        led_on: Led::ON,
        button: PinDriver::input(button, Pull::Up)?,
    };
    let wifi = Wifi::new(peripherals.modem, events, &settings)?;
    let first = if store.load()?.is_some() {
        Setup::rescue()
    } else {
        Setup::start(false)
    };
    let mut runner = Runner::new(settings, store, wifi, panel, first)?;
    loop {
        match runner.step()? {
            Progress::Offline => {}
            Progress::Online => {
                NetworkStore::open(nvs)?.set_rescue(false)?;
                break;
            }
            Progress::Forgotten => {
                EspNvs::new(nvs, MATTER_NAMESPACE, true)?.erase_all()?;
                break;
            }
        }
    }
    runner.restart().map_err(Into::into)
}
