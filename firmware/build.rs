//! Passes the settings of ESP-IDF on to the compiler.

fn main() {
    // The chip and the sdkconfig are exposed as cfgs by esp-idf-sys.
    println!("cargo::rustc-check-cfg=cfg(esp32, esp32c3, esp32s3, esp_idf_bt_nimble_enabled)");
    embuild::espidf::sysenv::output();
}
