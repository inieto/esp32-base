#!/usr/bin/env python3
"""Checks the pairing codes against those of the Matter SDK for its test device."""
import hashlib

import identity

PASSCODE, DISCRIMINATOR = 20202021, 3840
TEXT = "MT:-24J042C00KA0648G00"

assert identity.qr_text(PASSCODE, DISCRIMINATOR) == TEXT
assert identity.manual_code(PASSCODE, DISCRIMINATOR) == "3497-011-2332"
assert identity.manual_code(PASSCODE, DISCRIMINATOR, True) == "7497-011-2336\n55213-27694"

# The squares of a QR that a phone reads as TEXT.
squares = "".join("01"[dark] for row in identity.qr_modules(TEXT) for dark in row)
assert hashlib.sha256(squares.encode()).hexdigest() == (
    "6674af4fe23becec941e713e31462697063e946be7fb373fb2460291c3f46e18")

for chip in ("c3", "esp32", "s3"):
    assert identity.read_names(chip, "0123456789ab")["serial"] == "FFF1-8001-6789AB"
print("ok")
