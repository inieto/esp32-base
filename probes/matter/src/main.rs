//! Phase 1 probe: a Matter light over WiFi, to measure how much memory it takes.
//!
//! It uses the test certificate of `rs-matter`, valid for development only, with the names and the
//! pairing code of each board. Follows the
//! `light_wifi` example of `rs-matter-espidf` (MIT or Apache-2.0).
#![forbid(unsafe_code)]
#![recursion_limit = "256"]

/// The LED and the BOOT button: those of a C3 SuperMini, our only RISC-V board, or of most ESP32 boards.
#[cfg(target_arch = "riscv32")]
macro_rules! board_pins {
    ($peripherals:ident) => {
        ($peripherals.pins.gpio8, $peripherals.pins.gpio9)
    };
}
#[cfg(not(target_arch = "riscv32"))]
macro_rules! board_pins {
    ($peripherals:ident) => {
        ($peripherals.pins.gpio2, $peripherals.pins.gpio0)
    };
}

#[cfg(feature = "operational")]
mod join_home;
#[path = "../../../firmware/examples/probe/mod.rs"]
mod probe;

use std::cell::RefCell;
use std::pin::pin;
use std::sync::Arc;
#[cfg(feature = "operational")]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::thread::{Builder, sleep};
use std::time::Duration;

use anyhow::Context as _;
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::gpio::{Input, Level, Output, OutputPin, PinDriver, Pull};
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::hal::reset::restart;
use esp_idf_svc::hal::task::block_on;
use esp_idf_svc::http::Method;
use esp_idf_svc::http::server::{Configuration as HttpConfiguration, EspHttpServer};
use esp_idf_svc::io::Write as _;
use esp_idf_svc::io::vfs::MountedEventfs;
use esp_idf_svc::nvs::{EspCustomNvsPartition, EspDefaultNvsPartition, EspNvs};
use esp_idf_svc::sys::EspError;
use esp_idf_svc::timer::EspTaskTimerService;
use esp32_base_adapters_idf::heap::LocalMinimum;
#[cfg(feature = "operational")]
use esp32_base_adapters_idf::store::NetworkStore;
use esp32_base_adapters_idf::store::Settings;
use esp32_base_adapters_idf::wifi::HomeLink;
#[cfg(feature = "operational")]
use esp32_base_core::Network;
#[cfg(feature = "operational")]
use esp32_base_core::setup::{Action, Event, Problem, Setup};
use rs_matter_espidf::init_async_io;
use rs_matter_espidf::matter::crypto::{Crypto, default_crypto};
use rs_matter_espidf::matter::dm::clusters::app::on_off::test::TestOnOffDeviceLogic;
use rs_matter_espidf::matter::dm::clusters::app::on_off::{
    self, EffectVariantEnum, OnOffHandler, OnOffHooks, StartUpOnOffEnum,
};
use rs_matter_espidf::matter::dm::clusters::desc::{ClusterHandler as _, DescHandler};
#[cfg(feature = "operational")]
use rs_matter_espidf::matter::dm::clusters::net_comm::{Networks, WirelessCreds, store_networks};
use rs_matter_espidf::matter::dm::clusters::sw_diag::SwDiag as _;
use rs_matter_espidf::matter::dm::devices::DEV_TYPE_ON_OFF_LIGHT;
use rs_matter_espidf::matter::dm::devices::test::{DAC_PRIVKEY, TEST_DEV_ATT, TEST_DEV_DET};
use rs_matter_espidf::matter::dm::endpoints::ROOT_ENDPOINT_ID;
#[cfg(feature = "operational")]
use rs_matter_espidf::matter::dm::networks::wireless::WifiNetworks;
use rs_matter_espidf::matter::dm::{Async, Cluster, Dataver, EmptyHandler, Endpoint, Node};
use rs_matter_espidf::matter::pairing::{Spake2pVerifierPassword, Spake2pVerifierPasswordRef};
use rs_matter_espidf::matter::persist::VENDOR_KEYS_START;
#[cfg(feature = "operational")]
use rs_matter_espidf::matter::persist::{KvBlobStoreAccess, NETWORKS_KEY};
use rs_matter_espidf::matter::stack::MatterStack;
use rs_matter_espidf::matter::stack::wireless::BTP_BUMP_SIZE;
use rs_matter_espidf::matter::utils::futures::{Either, select};
use rs_matter_espidf::matter::utils::init::InitMaybeUninit;
use rs_matter_espidf::matter::utils::timers::Timer;
use rs_matter_espidf::matter::{
    BasicCommData, DevCommData, dm::clusters::basic_info::BasicInfoConfig,
};
use rs_matter_espidf::matter::{clusters, devices, root_endpoint};
use rs_matter_espidf::persist::EspKvBlobStore;
use rs_matter_espidf::sw_diag::EspSwDiag;
use rs_matter_espidf::wireless::{EspMatterWifi, EspWifiNetwork};

use probe::{PAGE, load, measure};

/// Signing during the pairing overflows the 10 KiB of the example of `rs-matter-espidf`.
const MATTER_THREAD_STACK: usize = 20 * 1024;
/// Rounds of five seconds with a network before the web starts, to let the pairing end. Without BLE
/// the light has a network before it pairs, and has to wait for the 15 minutes it takes at most.
const ROUNDS_BEFORE_WEB: u32 = if cfg!(feature = "operational") {
    192
} else {
    12
};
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
            clusters!(DescHandler::CLUSTER, Led::CLUSTER),
        ),
    ],
};

/// The LED of the board, as a Matter light. It is on whenever the board starts.
struct Led(RefCell<PinDriver<'static, Output>>);

impl Led {
    /// On a C3 mini board the LED hangs from 3.3 V, so a low level turns it on.
    const ON: Level = if cfg!(target_arch = "riscv32") {
        Level::Low
    } else {
        Level::High
    };

    fn new(pin: impl OutputPin + 'static) -> Result<Self, anyhow::Error> {
        Ok(Self(RefCell::new(PinDriver::output(pin)?)))
    }

    fn set(&self, on: bool) -> Result<(), EspError> {
        let level = if on { Self::ON } else { !Self::ON };
        self.0.borrow_mut().set_level(level)
    }
}

impl OnOffHooks for Led {
    const CLUSTER: Cluster<'static> = TestOnOffDeviceLogic::CLUSTER;
    const ON_OFF: bool = true;
    const START_UP_ON_OFF: Option<StartUpOnOffEnum> = Some(StartUpOnOffEnum::On);

    fn set_on_off(&self, on: bool) {
        println!("LIGHT,{on},{:?}", self.set(on));
    }

    async fn handle_off_with_effect(&self, _effect: EffectVariantEnum) {}
}

fn main() -> Result<(), anyhow::Error> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();
    measure("boot");
    println!("STACK,{}", size_of::<Stack>());

    let events = EspSystemEventLoop::take()?;
    let nvs = esp32_base_adapters_idf::nvs::open()?;
    #[cfg(feature = "operational")]
    let (store, network) = {
        let store = NetworkStore::open(nvs.clone())?;
        let network = store.load()?;
        match network {
            Some(network) if !store.needs_rescue()? => (store, network),
            _ => {
                let Err(error) = join_home::run(events, nvs, store);
                println!("SETUP,{error}");
                sleep(Duration::from_secs(10));
                restart();
            }
        }
    };
    // After the setup, which moves the radio on its own.
    let link = HomeLink::follow(&events, Settings::read_wifi_power()?)?;
    let online = link.online();
    #[cfg(feature = "operational")]
    let home = Home {
        store,
        network,
        online: online.clone(),
    };

    let matter = Builder::new().stack_size(MATTER_THREAD_STACK).spawn(|| {
        let result = block_on(pin!(run_matter(
            events,
            nvs,
            #[cfg(feature = "operational")]
            home,
        )));
        println!("MATTER,ended,{result:?}");
    })?;

    // One line every few seconds while someone adds the light to a home.
    let mut rounds_online = 0_u32;
    while !matter.is_finished() {
        let minimum = LocalMinimum::start()?;
        sleep(Duration::from_secs(5));
        measure("running");
        drop(minimum);
        measure_stacks()?;
        if online.load(Ordering::Relaxed) {
            rounds_online = rounds_online.saturating_add(1);
            if rounds_online == ROUNDS_BEFORE_WEB {
                measure_web()?;
                println!("DONE");
            }
        }
    }
    Ok(())
}

/// The bytes of stack that each task never used.
fn measure_stacks() -> Result<(), anyhow::Error> {
    print!("STACKS");
    EspSwDiag
        .thread_metrics(&mut |task| {
            let (name, free) = (task.name.unwrap_or("?"), task.stack_free_minimum);
            print!(",{name}={}", free.unwrap_or_default());
            Ok(())
        })
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    println!();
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

async fn run_matter(
    events: EspSystemEventLoop,
    nvs: EspDefaultNvsPartition,
    #[cfg(feature = "operational")] home: Home,
) -> Result<(), anyhow::Error> {
    let (names, code) =
        read_identity().context("no identity: write the board with tools/flash.sh")?;
    let names: &'static BasicInfoConfig<'static> = Box::leak(Box::new(names));
    // It has to live forever. In the heap, because the static memory of the ESP32 is too small.
    let stack = Box::leak(Box::<Stack>::new_uninit()).init_with(MatterStack::init(
        names,
        code,
        &TEST_DEV_ATT,
    ));

    let timers = EspTaskTimerService::new()?;
    let peripherals = Peripherals::take()?;
    let modem = peripherals.modem;
    let (led_pin, boot_pin) = board_pins!(peripherals);
    let led = Led::new(led_pin)?;
    let button = PinDriver::input(boot_pin, Pull::Up)?;
    // It unmounts when dropped, and `init_async_io` does not keep it: this has to own it.
    let event_fs = Arc::new(MountedEventfs::mount(3)?);
    init_async_io(event_fs.clone())?;

    let crypto = default_crypto(rand::rng(), DAC_PRIVKEY);
    let mut random = crypto.weak_rand()?;

    let on_off = OnOffHandler::new_standalone(
        Dataver::new_rand(&mut random),
        LIGHT,
        VENDOR_KEYS_START,
        &led,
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
            |endpoint, cluster| endpoint == LIGHT && cluster == Led::CLUSTER.id,
            Async(on_off::HandlerAdaptor(&on_off)),
        )
        .chain(
            |endpoint, cluster| endpoint == LIGHT && cluster == DescHandler::CLUSTER.id,
            Async(DescHandler::new(Dataver::new_rand(&mut random)).adapt()),
        );

    let mut store = EspKvBlobStore::new_default(nvs.clone())?;
    stack.startup(&crypto, &mut store).await?;
    let store = stack.kv(store);

    let wifi = EspMatterWifi::new_with_builtin_mdns(modem, events, timers, nvs.clone(), stack);
    #[cfg(feature = "operational")]
    {
        // The setup page is the only one that changes the network.
        store_wifi(&home.network, &store)?;
        println!("MODE,wifi");
        let light = pin!(stack.run_wifi_oper(wifi, &crypto, (NODE, &handler), &store, ()));
        match select(light, pin!(home.wait_until_lost(&button))).await {
            Either::First(result) => return Ok(result?),
            Either::Second(Action::OpenHotspot) => {
                println!("LOST,restarting");
                home.store.set_rescue(true)?;
                restart();
            }
            Either::Second(_) => home.store.forget()?,
        }
    }
    // Compiled out, not just skipped: the image would have all of BLE otherwise.
    #[cfg(not(feature = "operational"))]
    if stack.matter().has_fabrics() {
        println!("MODE,wifi");
        let light = pin!(stack.run_wifi_oper(wifi, &crypto, (NODE, &handler), &store, ()));
        if let Either::First(result) = select(light, pin!(wait_until_held(&button))).await {
            return Ok(result?);
        }
    } else {
        println!("MODE,pairing");
        #[cfg(not(feature = "serial-commissioning"))]
        let light = pin!(stack.run_wifi(wifi, &crypto, (NODE, &handler), &store, ()));
        #[cfg(feature = "serial-commissioning")]
        let light = pin!(stack.run_wifi_no_coex(wifi, &crypto, (NODE, &handler), &store, ()));
        let (paired, held) = (wait_until_paired(stack), wait_until_held(&button));
        match select(light, pin!(select(pin!(paired), pin!(held)))).await {
            Either::First(result) => return Ok(result?),
            // Bluetooth takes RAM until the board restarts, and a light in a home does not need it.
            Either::Second(Either::First(())) => {
                println!("PAIRED,restarting");
                restart();
            }
            Either::Second(Either::Second(())) => {}
        }
    }
    // The button was held: forget the home and its WiFi, and start again as a new light.
    let mut store = EspKvBlobStore::new_default(nvs)?;
    stack.reset(&crypto, (NODE, &handler), &mut store).await?;
    println!("FORGOTTEN,release the button");
    // The chip waits for a new program if it starts with this button pressed.
    let mut on = false;
    while button.is_low() {
        led.set(on)?;
        on = !on;
        Timer::after_millis(100).await;
    }
    restart()
}

/// Ends when the BOOT button has been down for five seconds without a break.
#[cfg(not(feature = "operational"))]
async fn wait_until_held(button: &PinDriver<'_, Input>) {
    let mut tenths = 0_u32;
    while tenths < 50 {
        Timer::after_millis(100).await;
        tenths = if button.is_low() {
            tenths.saturating_add(1)
        } else {
            0
        };
    }
}

/// Ends a while after the light joins a home, so that the app can finish its part.
#[cfg(not(feature = "operational"))]
async fn wait_until_paired(stack: &Stack) {
    let matter = stack.matter();
    // There is a fabric well before the end of the pairing: the window closes at the end.
    while !matter.has_fabrics() || matter.comm_window_state().is_open() {
        Timer::after_secs(1).await;
    }
    Timer::after_secs(15).await;
}

/// The home that the setup page found.
#[cfg(feature = "operational")]
struct Home {
    store: NetworkStore,
    network: Network,
    online: Arc<AtomicBool>,
}

#[cfg(feature = "operational")]
impl Home {
    /// Ends when someone holds the button, or after too long without the network. Matter moves the
    /// radio, so of what [`Setup`] decides only the end matters.
    async fn wait_until_lost(&self, button: &PinDriver<'_, Input>) -> Action {
        const ROUND: Duration = Duration::from_millis(100);
        let (mut setup, _) = Setup::start(true);
        let mut held = 0_u32;
        loop {
            Timer::after_millis(100).await;
            held = if button.is_low() {
                held.saturating_add(1)
            } else {
                0
            };
            let tick = Event::Tick {
                elapsed: ROUND,
                guests: false,
            };
            let event = if held >= 50 {
                Event::ButtonHeld
            } else if self.online.load(Ordering::Relaxed) {
                Event::Joined
            } else {
                Event::Failed(Problem::Other)
            };
            for action in [setup.handle(tick), setup.handle(event)] {
                if let Some(action @ (Action::Forget | Action::OpenHotspot)) = action {
                    return action;
                }
            }
        }
    }
}

/// Tells Matter which network to join.
#[cfg(feature = "operational")]
fn store_wifi(network: &Network, store: impl KvBlobStoreAccess) -> Result<(), anyhow::Error> {
    let mut networks = WifiNetworks::<1>::new();
    let creds = WirelessCreds::Wifi {
        ssid: network.name().as_bytes(),
        pass: network.password().as_bytes(),
    };
    Networks::add_or_update(&mut networks, &creds).map_err(|error| anyhow::anyhow!("{error:?}"))?;
    // Matter only connects to networks that are not in the middle of a change.
    networks.set_managed(true);
    store_networks(&mut networks, NETWORKS_KEY, store)?;
    Ok(())
}

/// Reads the names and the pairing code that `tools/flash.sh` wrote to this board.
fn read_identity() -> Result<(BasicInfoConfig<'static>, DevCommData<'static>), anyhow::Error> {
    let nvs = EspNvs::new(EspCustomNvsPartition::take("identity")?, "identity", false)?;
    let text = |key| {
        let mut buffer = [0; 33];
        let value = nvs.get_str(key, &mut buffer)?.context(key)?;
        // Matter needs it for as long as the board runs.
        Ok::<&'static str, anyhow::Error>(Box::leak(Box::from(value)))
    };
    let model = text("model")?;
    let names = BasicInfoConfig {
        vendor_name: text("manufacturer")?,
        product_name: model,
        device_name: model,
        serial_no: text("serial")?,
        ..TEST_DEV_DET
    };
    let passcode = nvs.get_u32("passcode")?.context("passcode")?;
    let code = BasicCommData {
        password: Spake2pVerifierPassword::new_from_ref(Spake2pVerifierPasswordRef::new(
            &passcode.to_le_bytes(),
        )),
        discriminator: nvs.get_u16("discriminator")?.context("discriminator")?,
    };
    Ok((names, DevCommData::Passcode(code)))
}
