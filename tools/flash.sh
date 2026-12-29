#!/usr/bin/env bash
# Writes an image built by tools/build.sh to a board. It OVERWRITES what the board has.
# It needs an active ESP-IDF environment.
# Usage: tools/flash.sh c3|esp32|s3 PORT [web|web-ble|mqtt|matter|matter-serial|matter-operational]
set -euo pipefail

case "${1:-}" in
  c3)    target=riscv32imc-esp-espidf  mcu=esp32c3 boot=0x0 ;;
  esp32) target=xtensa-esp32-espidf    mcu=esp32   boot=0x1000 ;;
  s3)    target=xtensa-esp32s3-espidf  mcu=esp32s3 boot=0x0 ;;
  *) echo "usage: $0 c3|esp32|s3 PORT [web|web-ble|mqtt|matter|matter-serial|matter-operational]" >&2; exit 2 ;;
esac
port=${2:?missing port}
cd "$(dirname "$0")/../firmware"
if [ -n "${3:-}" ]; then
  case "$3" in
    matter*) out=target/matter-$1/$target/release image=$out/$3.bin ;;
    *) out=target/$3-$1/$target/release image=$out/examples/probe_${3%-ble}.bin ;;
  esac
else
  out=target/$target/release image=$out/esp32-base-firmware.bin
fi

python "$IDF_PATH/components/partition_table/gen_esp32part.py" --quiet --flash-size 4MB partitions.csv "$out/partitions.bin"
# The Matter light needs to know who it is. The image for each board is kept in private/boards/.
identity=()
case "${3:-}" in matter*)
  # The WiFi key goes to the board, not to the image: erase the board afterwards.
  wifi=()
  if [ "$3" = matter-operational ]; then wifi=(--wifi); fi
  board=$(python ../tools/identity.py "$1" "$port" ${wifi[@]+"${wifi[@]}"})
  identity=(0xc000 "$board") ;;
esac
# An empty otadata makes the bootloader start the first slot.
head -c 8192 /dev/zero | LC_ALL=C tr '\0' '\377' > "$out/otadata.bin"
python -m esptool --chip "$mcu" --port "$port" --baud "${BAUD:-115200}" write_flash \
  "$boot" "$out/bootloader.bin" 0x8000 "$out/partitions.bin" 0x9000 "$out/otadata.bin" 0x10000 "$image" \
  ${identity[@]+"${identity[@]}"}
