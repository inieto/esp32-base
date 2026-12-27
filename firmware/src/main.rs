//! Reference firmware: the only place that knows the concrete adapters.
#![forbid(unsafe_code)]

use esp32_base_core::BuildInfo;

#[cfg(esp32)]
const CHIP: &str = "esp32";
#[cfg(esp32c3)]
const CHIP: &str = "esp32c3";
#[cfg(esp32s3)]
const CHIP: &str = "esp32s3";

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
}
