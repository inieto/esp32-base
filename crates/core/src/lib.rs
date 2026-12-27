//! Hardware-independent core of `esp32-base`.
//!
//! This crate is `no_std` and must never depend on ESP-IDF (see `docs/adr/0002`).
#![no_std]

mod build_info;

pub use build_info::BuildInfo;
