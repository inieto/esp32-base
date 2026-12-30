#!/usr/bin/env bash
# Writes a new key in an eFuse of a C3 or an S3, to encrypt what it saves. It CANNOT BE UNDONE: that
# block of the chip is used forever. It also erases the WiFi and the pairing that the board has.
# It asks before writing. Nobody can read the key afterwards, and no copy is kept.
# It needs an active ESP-IDF environment.
# Usage: tools/encryption_key.sh c3|s3 PORT
#        tools/encryption_key.sh c3|s3 --simulate FILE   No board: FILE keeps the simulated eFuses.
set -euo pipefail

case "${1:-}" in
  c3) mcu=esp32c3 ;;
  s3) mcu=esp32s3 ;;
  *) echo "usage: $0 c3|s3 PORT | --simulate FILE" >&2; exit 2 ;;
esac
port=${2:?missing port}
if [ "$port" = --simulate ]; then
  board=(--virt --path-efuse-file "${3:?missing file}")
else
  board=(--port "$port")
fi
efuse() { python -m espefuse --chip "$mcu" "${board[@]}" "$@"; }

# The same block as in firmware/sdkconfig.encrypted.
purpose=$(efuse summary --format value_only KEY_PURPOSE_5 | tail -1)
case "$purpose" in
  USER) ;;
  HMAC_UP) echo "This board already has a key."; exit 0 ;;
  *) echo "error: block 5 is in use, for $purpose" >&2; exit 1 ;;
esac

key=$(mktemp)
trap 'rm -f "$key"' EXIT
head -c 32 /dev/urandom > "$key"
efuse burn_key BLOCK_KEY5 "$key" HMAC_UP

# What was saved before is not encrypted.
if [ "$port" != --simulate ]; then
  python -m esptool --chip "$mcu" --port "$port" erase_region 0x3E0000 0x20000
fi
