fn main() {
    // The chip is exposed as a cfg by esp-idf-sys.
    println!("cargo::rustc-check-cfg=cfg(esp32, esp32c3, esp32s3)");
    embuild::espidf::sysenv::output();
}
