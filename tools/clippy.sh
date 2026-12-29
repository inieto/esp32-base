#!/usr/bin/env bash
# Checks the firmware and its probes with clippy, for the ESP32. Any warning is an error.
# Usage: tools/clippy.sh [base|ble|matter]   Without a part, it checks all of them.
set -euo pipefail
cd "$(dirname "$0")/../firmware"
export MCU=esp32 CARGO_WORKSPACE_DIR=$PWD
# Placeholders: this checks the code and builds no image.
export WIFI_SSID=ssid WIFI_PASS=password MQTT_URL=mqtts://localhost MQTT_CA=/dev/null

check() { cargo +esp clippy --release --locked --target xtensa-esp32-espidf "$@" -- -D warnings; }

part() {
  case "$1" in
    base) check --workspace --bins --lib --example probe_web --example probe_mqtt ;;
    ble)
      ESP_IDF_SDKCONFIG_DEFAULTS="sdkconfig.defaults;sdkconfig.ble" \
      CARGO_TARGET_DIR=target/web-ble-esp32 check --example probe_web ;;
    matter)
      export ESP_IDF_SDKCONFIG_DEFAULTS="sdkconfig.defaults;sdkconfig.ble;sdkconfig.matter"
      export CARGO_TARGET_DIR=$PWD/target/matter-esp32
      check --manifest-path ../probes/matter/Cargo.toml
      check --manifest-path ../probes/matter/Cargo.toml --features operational ;;
    *) echo "usage: $0 [base|ble|matter]" >&2; exit 2 ;;
  esac
}

if [ $# -gt 0 ]; then part "$1"; else part base; part ble; part matter; fi
