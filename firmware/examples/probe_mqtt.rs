//! Phase 1 probe: how much memory WiFi, a web server and MQTT over TLS take together.
//!
//! It joins a real network and talks to `tools/mqtt_broker.sh`. The credentials end up in the
//! image, so erase the board afterwards. Build it with `tools/build.sh CHIP mqtt`, which takes
//! them from `private/wifi.env`.

mod probe;

use std::error::Error;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::http::server::{Configuration as HttpConfiguration, EspHttpServer};
use esp_idf_svc::http::Method;
use esp_idf_svc::io::Write as _;
use esp_idf_svc::mqtt::client::{EspMqttClient, EventPayload, MqttClientConfiguration, QoS};
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::sys;
use esp_idf_svc::tls::X509;
use esp_idf_svc::wifi::{AuthMethod, BlockingWifi, ClientConfiguration, Configuration, EspWifi};

use probe::{load, measure, PAGE};

static CONNECTED: AtomicBool = AtomicBool::new(false);
static ACKNOWLEDGED: AtomicU32 = AtomicU32::new(0);

fn main() -> Result<(), Box<dyn Error>> {
    sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    measure("boot");

    let events = EspSystemEventLoop::take()?;
    // Kept out of the driver, so that it does not store the credentials in flash.
    let _nvs = EspDefaultNvsPartition::take()?;
    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(Peripherals::take()?.modem, events.clone(), None)?,
        events,
    )?;
    wifi.set_configuration(&Configuration::Client(ClientConfiguration {
        ssid: env!("WIFI_SSID").try_into().map_err(|_| "ssid")?,
        password: env!("WIFI_PASS").try_into().map_err(|_| "password")?,
        auth_method: AuthMethod::WPA2Personal,
        ..Default::default()
    }))?;
    wifi.start()?;
    while let Err(error) = wifi.connect().and_then(|()| wifi.wait_netif_up()) {
        println!("WIFI,retry,{error}");
        sleep(Duration::from_secs(2));
    }
    println!("WIFI,connected");
    measure("wifi");

    let mut server = EspHttpServer::new(&HttpConfiguration::default())?;
    server.fn_handler("/", Method::Get, |request| {
        request.into_ok_response()?.write_all(&PAGE)
    })?;
    measure("web");

    // SAFETY: it only resets the statistics of the heap.
    unsafe { sys::heap_caps_monitor_local_minimum_free_size_start() };
    let start = Instant::now();
    let mut client = EspMqttClient::new_cb(
        env!("MQTT_URL"),
        &MqttClientConfiguration {
            client_id: Some("esp32-base-probe"),
            server_certificate: Some(X509::pem_until_nul(include_bytes!(env!("MQTT_CA")))),
            ..Default::default()
        },
        |event| match event.payload() {
            EventPayload::Connected(_) => CONNECTED.store(true, Ordering::Release),
            EventPayload::Published(_) => {
                ACKNOWLEDGED.fetch_add(1, Ordering::Relaxed);
            }
            EventPayload::Error(error) => println!("MQTT,error,{error}"),
            _ => {}
        },
    )?;
    while !CONNECTED.load(Ordering::Acquire) {
        sleep(Duration::from_millis(20));
    }
    println!("MQTT,connected,{} ms", start.elapsed().as_millis());
    measure("tls-handshake");
    // SAFETY: as above.
    unsafe { sys::heap_caps_monitor_local_minimum_free_size_stop() };

    let mut sent = 0;
    load("load", || {
        let payload = [b'm'; 256];
        match client.publish("esp32-base/probe", QoS::AtLeastOnce, false, &payload) {
            Ok(_) => sent += 1,
            Err(error) => println!("MQTT,publish,{error}"),
        }
    });

    sleep(Duration::from_secs(3));
    println!("MQTT,{sent},{}", ACKNOWLEDGED.load(Ordering::Relaxed));
    measure("idle");
    println!("DONE");
    loop {
        sleep(Duration::from_secs(60));
    }
}
