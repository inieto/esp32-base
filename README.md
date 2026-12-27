# esp32-base

A reusable, modular base for ESP32 projects in Rust, from the ESP32-C3 to the ESP32-S3, with a
hexagonal architecture.

**Status: early design.** Today it only prints a boot line. It builds for the three chips and has
**not been tested on hardware** yet.

| Chip | Builds | Tested on hardware |
|---|:-:|:-:|
| ESP32-C3 | yes | no |
| ESP32 | yes | no |
| ESP32-S3 | yes | no |

Planned: web interface and API, Matter for Google Home, BLE, LoRa and ESP-NOW mesh, display, GPS,
cellular, MQTT and camera. See the [plan](docs/PLAN.md), the [options](docs/CONFIGURACION.md) and the
[glossary](docs/GLOSARIO.md) (in Spanish), and the [decisions](docs/adr/).

## Build

You need [rustup](https://rustup.rs), CMake, Ninja and Python 3, plus:

```bash
rustup toolchain install stable --profile minimal -c clippy -c rustfmt
rustup toolchain install nightly-2026-10-19 --profile minimal -c rust-src
cargo +stable install ldproxy --version 0.3.5 --locked
```

For the ESP32 and the S3, also install [espup](https://github.com/esp-rs/espup) and run:

```bash
espup install --targets esp32,esp32s3 --std --toolchain-version 1.100.0.0
. ~/export-esp.sh
```

Then:

```bash
tools/build.sh c3        # or: esp32, s3
```

The first build downloads ESP-IDF v5.5.5 into `firmware/.embuild`. To use a copy you already have,
source its `export.sh` first.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Contributions are accepted under
both.
