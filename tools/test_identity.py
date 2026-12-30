#!/usr/bin/env python3
"""Checks the codes of the boards. Those of Matter, against its SDK for its test device."""
import hashlib
import tempfile
from pathlib import Path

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
    setup = identity.read_setup(identity.read_config(chip, "0123456789ab"), {})
    assert setup["setup_name"].endswith("-6789AB") and setup["setup_addr"] == 0xC0A80001
    assert len(setup["setup_pass"].split()) == 4 and setup["setup_pass"].isascii()

# A printed label stays valid, unless someone changes the number of words.
CONFIG = {"setup_name": "demo", "setup_address": "10.0.0.1", "setup_password": "words",
          "setup_words": "4"}
saved = {"setup_pass": "Auto Lemon House Slow"}
assert identity.read_setup(CONFIG, saved)["setup_pass"] == "Auto Lemon House Slow"
assert len(identity.read_setup(CONFIG | {"setup_words": "5"}, saved)["setup_pass"].split()) == 5
assert "setup_pass" not in identity.read_setup(CONFIG | {"setup_password": "open"}, saved)
words = (identity.ROOT / "tools/words.txt").read_text().split()
assert len(set(words)) == 2048 and all(3 <= len(word) <= 8 for word in words)

assert identity.wifi_text("a;b", 'c"d') == r'WIFI:T:WPA;S:a\;b;P:c\"d;;'
assert identity.wifi_text("demo", None) == "WIFI:T:nopass;S:demo;;"

with tempfile.TemporaryDirectory() as folder:
    label = Path(folder) / "label.svg"
    demo = {"setup_name": "a<b", "setup_addr": 0x0A000001, "setup_pass": "Auto Lemon House Slow"}
    identity.write_label(label, "Board", demo, "7497-011-2336\n55213-27694")
    svg = label.read_text(encoding="utf-8")
    for text in ("a&lt;b", "Auto Lemon House Slow", "http://10.0.0.1", "7497-011-2336-55213-27694"):
        assert f">{text}<" in svg
    # Without Matter there is nothing to pair, and an open network has no password.
    identity.write_label(label, "Board", {"setup_name": "demo", "setup_addr": 0x0A000001})
    svg = label.read_text(encoding="utf-8")
    assert "Sin contraseña" in svg and "Google Home" not in svg
print("ok")
