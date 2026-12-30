//! What `esp-idf-svc` cannot do with the WiFi radio.
#![expect(
    unsafe_code,
    reason = "esp-idf-svc cannot limit the power, or connect without owning the driver"
)]

use esp_idf_svc::sys::{EspError, esp, esp_wifi_connect, esp_wifi_set_max_tx_power};

/// Sets the most that the radio may use, in dBm. It needs the radio on, and lasts until it is off.
pub(crate) fn limit_power(dbm: u8) -> Result<(), EspError> {
    // ESP-IDF counts in quarters of a dBm.
    let quarters = i8::try_from(dbm).unwrap_or(i8::MAX).saturating_mul(4);
    // SAFETY: it takes a number, and ESP-IDF rejects a bad one or a radio that is off.
    esp!(unsafe { esp_wifi_set_max_tx_power(quarters) })
}

/// Tries again to join the network that someone else configured.
pub(crate) fn join_again() -> Result<(), EspError> {
    // SAFETY: it has no preconditions, and ESP-IDF rejects a radio that is off.
    esp!(unsafe { esp_wifi_connect() })
}
