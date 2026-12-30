//! Passes the settings of ESP-IDF on to the compiler.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(esp_idf_nvs_encryption, esp_idf_efuse_virtual)");
    embuild::espidf::sysenv::output();
}
