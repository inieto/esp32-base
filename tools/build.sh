#!/usr/bin/env bash
# Builds the reference firmware, or a phase 1 probe, for one chip and checks that it fits.
# Usage: tools/build.sh c3|esp32|s3 [web|web-ble]
set -euo pipefail

usage() { echo "usage: $0 c3|esp32|s3 [web|web-ble]" >&2; exit 2; }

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
  web|web-ble)
    args=(--example probe_web) dir=target/$2-$1 elf=examples/probe_web
    # Each probe has its own ESP-IDF configuration, so it needs its own build directory.
    export CARGO_TARGET_DIR=$dir CARGO_WORKSPACE_DIR=$PWD
    if [ "$2" = web-ble ]; then export ESP_IDF_SDKCONFIG_DEFAULTS="sdkconfig.defaults;sdkconfig.ble"; fi ;;
  *) usage ;;
esac

cargo "+$toolchain" build --release --locked --target "$target" "${args[@]}"

# esptool comes with ESP-IDF: from the active environment, or from the copy embuild installs.
python=$(ls -d "${IDF_PYTHON_ENV_PATH:-none}/bin/python" .embuild/espressif/python_env/*/bin/python 2>/dev/null | head -1 || true)
[ -n "$python" ] || { echo "error: no ESP-IDF Python environment found" >&2; exit 1; }
image="$dir/$target/release/$elf"
"$python" -m esptool --chip "$mcu" elf2image --flash_size 4MB -o "$image.bin" "$image" >/dev/null
echo "firmware/$image.bin"
python3 "$root/tools/check_size.py" "$image.bin" partitions.csv
