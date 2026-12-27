//! Phase 1 probe: how much memory WiFi, a web server and BLE take together.
//!
//! It needs no credentials: the board opens a hidden WiFi network with a random password
//! and sends the web requests to itself. BLE is included when NimBLE is enabled in the
//! sdkconfig. Build it with `tools/build.sh CHIP web` or `tools/build.sh CHIP web-ble`.
//!
//! Each `MEASURE` line has the free, minimum free and largest block of internal RAM. The
//! minimum is the one since boot, or since the start of the load in the `load` stages.

mod probe;

use std::error::Error;
use std::thread::sleep;
use std::time::Duration;

use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::http::server::{Configuration as HttpConfiguration, EspHttpServer};
use esp_idf_svc::http::Method;
use esp_idf_svc::io::Write as _;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::sys;
use esp_idf_svc::wifi::{
    AccessPointConfiguration, AuthMethod, BlockingWifi, ClientConfiguration, Configuration, EspWifi,
};

use probe::{load, measure, PAGE};

fn random_password() -> String {
    // SAFETY: esp_random has no preconditions.
    (0..2)
        .map(|_| format!("{:08x}", unsafe { sys::esp_random() }))
        .collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    measure("boot");

    let (wifi_modem, _bt_modem) = Peripherals::take()?.modem.split();
    #[cfg(esp_idf_bt_nimble_enabled)]
    let mut bt_modem = _bt_modem;
    let events = EspSystemEventLoop::take()?;
    let nvs = EspDefaultNvsPartition::take()?;

    let mut wifi =
        BlockingWifi::wrap(EspWifi::new(wifi_modem, events.clone(), Some(nvs))?, events)?;
    // Station plus access point: the rescue network, the most expensive mode we use.
    wifi.set_configuration(&Configuration::Mixed(
        ClientConfiguration::default(),
        AccessPointConfiguration {
            ssid: "esp32-base-probe".try_into().map_err(|_| "ssid")?,
            ssid_hidden: true,
            auth_method: AuthMethod::WPA2Personal,
            password: random_password()
                .as_str()
                .try_into()
                .map_err(|_| "password")?,
            ..Default::default()
        },
    ))?;
    wifi.start()?;
    sleep(Duration::from_secs(1));
    measure("wifi");

    let mut server = EspHttpServer::new(&HttpConfiguration::default())?;
    server.fn_handler("/", Method::Get, |request| {
        request.into_ok_response()?.write_all(&PAGE)
    })?;
    measure("web");

    #[cfg(esp_idf_bt_nimble_enabled)]
    let ble = {
        // SAFETY: there is no other BLE driver.
        let driver = ble::start(unsafe { bt_modem.reborrow() })?;
        measure("ble");
        driver
    };

    load("load", || ());

    #[cfg(esp_idf_bt_nimble_enabled)]
    {
        drop(ble);
        sleep(Duration::from_secs(1));
        measure("ble-off");

        // SAFETY: the previous driver has been dropped.
        let ble = ble::start(unsafe { bt_modem.reborrow() })?;
        measure("ble-on-again");
        drop(ble);
        sleep(Duration::from_secs(1));
        measure("ble-off-again");

        // Also gives back what BLE reserves at boot. It cannot start again until a restart.
        // SAFETY: the driver is dropped, so nothing uses the controller.
        sys::esp!(unsafe { sys::esp_bt_mem_release(sys::esp_bt_mode_t_ESP_BT_MODE_BTDM) })?;
        measure("ble-released");
        load("load-without-ble", || ());
    }

    sleep(Duration::from_secs(3));
    measure("idle");
    println!("DONE");
    loop {
        sleep(Duration::from_secs(60));
    }
}

#[cfg(esp_idf_bt_nimble_enabled)]
mod ble {
    use std::error::Error;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::sleep;
    use std::time::Duration;

    use esp_idf_svc::ble::gap::{BleAdvFields, BleAdvParams};
    use esp_idf_svc::ble::{ensure_addr, BleDriver, BleUuid, HostEvent};
    use esp_idf_svc::gatt_services;
    use esp_idf_svc::hal::modem::BluetoothModemPeripheral;

    const NAME: &str = "esp32-base-probe";
    const SERVICE: BleUuid = BleUuid::uuid128(0x5a1c_0001_9d3b_4c55_8f27_6b1e_2f40_77a1);
    const VALUE: BleUuid = BleUuid::uuid128(0x5a1c_0002_9d3b_4c55_8f27_6b1e_2f40_77a1);

    gatt_services!(SERVICES {
        primary(SERVICE) {
            chr(VALUE, Write);
        }
    });

    static READY: AtomicBool = AtomicBool::new(false);

    /// Starts the host with one service and advertises it. Whoever connects can do nothing.
    pub fn start<'a>(
        modem: impl BluetoothModemPeripheral + 'a,
    ) -> Result<impl Sized + 'a, Box<dyn Error>> {
        READY.store(false, Ordering::Release);
        let driver = BleDriver::new_with_services(modem, &SERVICES)?;
        driver.host_subscribe(|event| {
            if let HostEvent::Sync = event {
                READY.store(true, Ordering::Release);
            }
        });
        driver.start()?;
        for _ in 0..50 {
            if READY.load(Ordering::Acquire) {
                break;
            }
            sleep(Duration::from_millis(100));
        }
        ensure_addr(false)?;
        driver.set_device_name(NAME)?;
        driver.adv_set_fields(&BleAdvFields {
            flags: 0x06,
            name: Some(NAME),
            ..Default::default()
        })?;
        driver.adv_start(
            0,
            &BleAdvParams {
                conn_mode: 2,
                disc_mode: 2,
                ..Default::default()
            },
        )?;
        println!("BLE,advertising");
        Ok(driver)
    }
}
