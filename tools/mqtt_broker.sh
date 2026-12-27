#!/usr/bin/env bash
# Starts the probe's MQTT broker with throwaway certificates in private/mqtt.
# Usage: tools/mqtt_broker.sh ADDRESS_OF_THIS_COMPUTER [--certificates-only]
set -euo pipefail
address=${1:?missing address}
root=$(cd "$(dirname "$0")/.." && pwd)
dir=$root/private/mqtt
mkdir -p "$dir"
cd "$dir"
if [ "$(cat address 2>/dev/null || true)" != "$address" ]; then
  printf '[req]\ndistinguished_name=dn\n[dn]\n[ca]\nbasicConstraints=critical,CA:TRUE\n[server]\nsubjectAltName=IP:%s\n' "$address" > openssl.cnf
  openssl req -x509 -newkey rsa:2048 -nodes -days 30 -subj "/CN=esp32-base probe CA" \
    -config openssl.cnf -extensions ca -keyout ca.key -out ca.pem 2>/dev/null
  openssl req -newkey rsa:2048 -nodes -subj "/CN=$address" -config openssl.cnf -keyout server.key -out server.csr 2>/dev/null
  openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 30 \
    -extfile openssl.cnf -extensions server -out server.pem 2>/dev/null
  { cat ca.pem; printf '\0'; } > ca.pem.nul
  echo "$address" > address
fi
[ "${2:-}" = --certificates-only ] || exec python3 "$root/tools/mqtt_broker.py" server.pem server.key 8883
