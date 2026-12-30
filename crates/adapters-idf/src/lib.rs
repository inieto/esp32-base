//! Adapters of `esp32-base` for ESP-IDF.
//!
//! This is the only crate that may contain `unsafe` code, and only in the modules that say so.

pub mod heap;
pub mod nvs;
pub mod portal;
mod radio;
pub mod setup;
pub mod store;
pub mod wifi;
