//! Passes the settings of ESP-IDF on to the compiler.

fn main() {
    embuild::espidf::sysenv::output();
}
