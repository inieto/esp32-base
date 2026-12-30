#!/usr/bin/env bash
# Builds the reference firmware, or a phase 1 probe, for one chip and checks that it fits.
# Usage: tools/build.sh c3|esp32|s3 [web|web-ble|mqtt|matter|matter-serial|matter-operational]
# ENCRYPTED=1 encrypts what the board saves, on a C3 or an S3 with a key (tools/encryption_key.sh).
# ENCRYPTED=simulated tests that without a key: it protects nothing.
set -euo pipefail

usage() { echo "usage: $0 c3|esp32|s3 [web|web-ble|mqtt|matter|matter-serial|matter-operational]" >&2; exit 2; }

case "${1:-}" in
  c3)    toolchain=nightly-2026-10-19 target=riscv32imc-esp-espidf  mcu=esp32c3 ;;
  esp32) toolchain=esp                target=xtensa-esp32-espidf    mcu=esp32 ;;
  s3)    toolchain=esp                target=xtensa-esp32s3-espidf  mcu=esp32s3 ;;
  *) usage ;;
esac

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root/firmware"
export MCU=$mcu

case "${2:-}" in
  "") args=(--bin esp32-base-firmware) dir=target elf=esp32-base-firmware ;;
  web|web-ble|mqtt)
    example=probe_${2%-ble}
    args=(--example "$example") dir=target/$2-$1 elf=examples/$example
    # Each probe has its own ESP-IDF configuration, so it needs its own build directory.
    export CARGO_TARGET_DIR=$dir CARGO_WORKSPACE_DIR=$PWD
    if [ "$2" = web-ble ]; then export ESP_IDF_SDKCONFIG_DEFAULTS="sdkconfig.defaults;sdkconfig.ble"; fi
    if [ "$2" = mqtt ]; then
      # WIFI_SSID and WIFI_PASS. They end up in the image: never share it, and erase the board.
      set -a; . "$root/private/wifi.env"; set +a
      export MQTT_CA=$root/private/mqtt/ca.pem.nul
      MQTT_URL="mqtts://$(cat "$root/private/mqtt/address"):8883"; export MQTT_URL
    fi ;;
  matter|matter-serial|matter-operational)
    # A separate package: see its features in Cargo.toml.
    args=(--manifest-path "$root/probes/matter/Cargo.toml") dir=target/matter-$1 elf=matter-probe
    case "$2" in
      matter-serial) args+=(--features serial-commissioning) ;;
      matter-operational) args+=(--features operational) ;;
    esac
    export CARGO_TARGET_DIR=$PWD/$dir CARGO_WORKSPACE_DIR=$PWD
    export ESP_IDF_SDKCONFIG_DEFAULTS="sdkconfig.defaults;sdkconfig.ble;sdkconfig.matter" ;;
  *) usage ;;
esac

case "${ENCRYPTED:-}" in
  "") ;;
  1|simulated)
    [ "$1" != esp32 ] || { echo "error: the ESP32 cannot encrypt what it saves" >&2; exit 1; }
    case "${2:-}" in ""|matter*) ;; *) echo "error: this probe saves nothing" >&2; exit 1 ;; esac
    dir=$([ "$dir" = target ] && echo "target/base-$1" || echo "$dir")-encrypted-$ENCRYPTED
    export CARGO_TARGET_DIR=$PWD/$dir CARGO_WORKSPACE_DIR=$PWD
    ESP_IDF_SDKCONFIG_DEFAULTS="${ESP_IDF_SDKCONFIG_DEFAULTS:-sdkconfig.defaults};sdkconfig.encrypted"
    if [ "$ENCRYPTED" = simulated ]; then ESP_IDF_SDKCONFIG_DEFAULTS+=";sdkconfig.simulated"; fi
    export ESP_IDF_SDKCONFIG_DEFAULTS ;;
  *) echo "error: ENCRYPTED must be 1 or simulated" >&2; exit 2 ;;
esac

# Warnings are errors only for our code: cargo does not show those of the dependencies.
cargo "+$toolchain" build --release --locked --target "$target" "${args[@]}"

# esptool comes with ESP-IDF: from the active environment, or from the copy embuild installs.
python=$(ls -d "${IDF_PYTHON_ENV_PATH:-none}/bin/python" .embuild/espressif/python_env/*/bin/python 2>/dev/null | head -1 || true)
[ -n "$python" ] || { echo "error: no ESP-IDF Python environment found" >&2; exit 1; }
image="$dir/$target/release/$elf"
bin="$image.bin"
# The Matter variants share a directory, to build the dependencies only once.
case "${2:-}" in matter*) bin="$dir/$target/release/$2.bin" ;; esac
"$python" -m esptool --chip "$mcu" elf2image --flash_size 4MB -o "$bin" "$image" >/dev/null
echo "firmware/$bin"
python3 "$root/tools/check_size.py" "$bin" partitions.csv
