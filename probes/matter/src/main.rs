//! Phase 1 probe: a Matter light over WiFi, to measure how much memory it takes.
//!
//! It uses the test identity of `rs-matter`, valid for development only. Follows the
//! `light_wifi` example of `rs-matter-espidf` (MIT or Apache-2.0).
#![forbid(unsafe_code)]
#![recursion_limit = "256"]

#[path = "../../../firmware/examples/probe/mod.rs"]
mod probe;

use std::pin::pin;
use std::sync::Arc;
use std::thread::{Builder, sleep};
use std::time::Duration;

use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::hal::task::block_on;
use esp_idf_svc::http::Method;
use esp_idf_svc::http::server::{Configuration as HttpConfiguration, EspHttpServer};
use esp_idf_svc::io::Write as _;
use esp_idf_svc::io::vfs::MountedEventfs;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::timer::EspTaskTimerService;
use esp32_base_adapters_idf::heap::LocalMinimum;
use rs_matter_espidf::init_async_io;
use rs_matter_espidf::matter::crypto::{Crypto, default_crypto};
use rs_matter_espidf::matter::dm::clusters::app::on_off::test::TestOnOffDeviceLogic;
use rs_matter_espidf::matter::dm::clusters::app::on_off::{self, OnOffHandler, OnOffHooks};
use rs_matter_espidf::matter::dm::clusters::desc::{ClusterHandler as _, DescHandler};
use rs_matter_espidf::matter::dm::devices::DEV_TYPE_ON_OFF_LIGHT;
use rs_matter_espidf::matter::dm::devices::test::{
    DAC_PRIVKEY, TEST_DEV_ATT, TEST_DEV_COMM, TEST_DEV_DET,
};
use rs_matter_espidf::matter::dm::endpoints::ROOT_ENDPOINT_ID;
use rs_matter_espidf::matter::dm::{Async, Dataver, EmptyHandler, Endpoint, Node};
use rs_matter_espidf::matter::persist::VENDOR_KEYS_START;
use rs_matter_espidf::matter::stack::MatterStack;
use rs_matter_espidf::matter::stack::wireless::BTP_BUMP_SIZE;
use rs_matter_espidf::matter::utils::init::InitMaybeUninit;
use rs_matter_espidf::matter::{clusters, devices, root_endpoint};
use rs_matter_espidf::persist::EspKvBlobStore;
use rs_matter_espidf::sw_diag::EspSwDiag;
use rs_matter_espidf::wireless::{EspMatterWifi, EspWifiNetwork};

use probe::{PAGE, load, measure};

const MATTER_THREAD_STACK: usize = 10 * 1024;
const BUMP_SIZE: usize = if cfg!(feature = "serial-commissioning") {
    30_000 + BTP_BUMP_SIZE
} else {
    18_000 + BTP_BUMP_SIZE
};

type Stack = MatterStack<'static, BUMP_SIZE, EspWifiNetwork>;

const LIGHT: u16 = 1;

const NODE: Node<'_> = Node {
    endpoints: &[
        root_endpoint!(wifi, sw_diag(heap, watermarks, thread)),
        Endpoint::new(
            LIGHT,
            devices!(DEV_TYPE_ON_OFF_LIGHT),
            clusters!(DescHandler::CLUSTER, TestOnOffDeviceLogic::CLUSTER),
        ),
    ],
};

fn main() -> Result<(), anyhow::Error> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    measure("boot");
    println!("STACK,{}", size_of::<Stack>());

    let matter = Builder::new().stack_size(MATTER_THREAD_STACK).spawn(|| {
        let result = block_on(pin!(run_matter()));
        println!("MATTER,ended,{result:?}");
    })?;

    sleep(Duration::from_secs(10));
    measure("matter");
    // There is no network until the light is added to a home, so there can be no web either.
    if cfg!(not(feature = "serial-commissioning")) {
        measure_web()?;
    }
    println!("DONE");

    // From here on, one line every few seconds while someone adds the light to a home.
    while !matter.is_finished() {
        let _minimum = LocalMinimum::start()?;
        sleep(Duration::from_secs(5));
        measure("running");
    }
    Ok(())
}

fn measure_web() -> Result<(), anyhow::Error> {
    let mut server = EspHttpServer::new(&HttpConfiguration::default())?;
    server.fn_handler("/", Method::Get, |request| {
        request.into_ok_response()?.write_all(&PAGE)
    })?;
    measure("matter+web");
    load("load", || ()).map_err(|error| anyhow::anyhow!("{error}"))?;
    Ok(())
}

async fn run_matter() -> Result<(), anyhow::Error> {
    // It has to live forever. In the heap, because the static memory of the ESP32 is too small.
    let stack = Box::leak(Box::<Stack>::new_uninit()).init_with(MatterStack::init(
        &TEST_DEV_DET,
        TEST_DEV_COMM,
        &TEST_DEV_ATT,
    ));

    let events = EspSystemEventLoop::take()?;
    let timers = EspTaskTimerService::new()?;
    let nvs = EspDefaultNvsPartition::take()?;
    let modem = Peripherals::take()?.modem;
    // It unmounts when dropped, and `init_async_io` does not keep it: this has to own it.
    let event_fs = Arc::new(MountedEventfs::mount(3)?);
    init_async_io(event_fs.clone())?;

    let crypto = default_crypto(rand::rng(), DAC_PRIVKEY);
    let mut random = crypto.weak_rand()?;

    let on_off = OnOffHandler::new_standalone(
        Dataver::new_rand(&mut random),
        LIGHT,
        VENDOR_KEYS_START,
        TestOnOffDeviceLogic::new(false),
    );
    let handler = EmptyHandler
        .chain(
            |endpoint, _| endpoint == ROOT_ENDPOINT_ID,
            Async(MatterStack::<0, EspWifiNetwork>::root_handler(
                stack.matter(),
                &EspSwDiag,
                &mut random,
            )),
        )
        .chain(
            |endpoint, cluster| endpoint == LIGHT && cluster == TestOnOffDeviceLogic::CLUSTER.id,
            Async(on_off::HandlerAdaptor(&on_off)),
        )
        .chain(
            |endpoint, cluster| endpoint == LIGHT && cluster == DescHandler::CLUSTER.id,
            Async(DescHandler::new(Dataver::new_rand(&mut random)).adapt()),
        );

    let mut store = EspKvBlobStore::new_default(nvs.clone())?;
    stack.startup(&crypto, &mut store).await?;
    let store = stack.kv(store);

    let wifi = EspMatterWifi::new_with_builtin_mdns(modem, events, timers, nvs, stack);
    #[cfg(not(any(feature = "serial-commissioning", feature = "operational")))]
    pin!(stack.run_wifi(wifi, &crypto, (NODE, handler), &store, ())).await?;
    #[cfg(feature = "serial-commissioning")]
    pin!(stack.run_wifi_no_coex(wifi, &crypto, (NODE, handler), &store, ())).await?;
    #[cfg(feature = "operational")]
    pin!(stack.run_wifi_oper(wifi, &crypto, (NODE, handler), &store, ())).await?;
    Ok(())
}
