#!/usr/bin/env bash
# Builds the reference firmware for one chip and checks that it fits.
# Usage: tools/build.sh c3|esp32|s3 [extra cargo arguments]
set -euo pipefail

case "${1:-}" in
  c3)    toolchain=nightly-2026-10-19 target=riscv32imc-esp-espidf  mcu=esp32c3 ;;
  esp32) toolchain=esp                target=xtensa-esp32-espidf    mcu=esp32 ;;
  s3)    toolchain=esp                target=xtensa-esp32s3-espidf  mcu=esp32s3 ;;
  *) echo "usage: $0 c3|esp32|s3 [extra cargo arguments]" >&2; exit 2 ;;
esac
shift

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root/firmware"
MCU=$mcu cargo "+$toolchain" build --release --locked --target "$target" "$@"

# esptool comes with ESP-IDF: from the active environment, or from the copy embuild installs.
python=$(ls -d "${IDF_PYTHON_ENV_PATH:-none}/bin/python" .embuild/espressif/python_env/*/bin/python 2>/dev/null | head -1 || true)
[ -n "$python" ] || { echo "error: no ESP-IDF Python environment found" >&2; exit 1; }
out="target/$target/release/esp32-base-firmware"
"$python" -m esptool --chip "$mcu" elf2image --flash_size 4MB -o "$out.bin" "$out" >/dev/null
python3 "$root/tools/check_size.py" "$out.bin" partitions.csv
