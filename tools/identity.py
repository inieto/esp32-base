#!/usr/bin/env python3
"""Prepares the identity of a board: its names, and a pairing code of its own with its QR.

The code is random and made only once per board, so a printed QR stays valid. Everything goes to
private/boards/, which git ignores: whoever has the code can pair the board.
It needs an active ESP-IDF environment. Prints the path of the image for the `identity` partition.
"""
import argparse
import configparser
import csv
import json
import os
import re
import secrets
import shlex
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# The test numbers of Matter. They must match the certificate in the firmware.
VENDOR_ID, PRODUCT_ID = 0xFFF1, 0x8001
DISCOVERY_BLE = 2
DISCOVERY_IP = 4
PARTITION_SIZE = 0x4000
# The Matter specification does not allow these.
WEAK_PASSCODES = {int(str(digit) * 8) for digit in range(10)} | {12345678, 87654321}


def new_passcode():
    while True:
        code = secrets.randbelow(99999999)
        if code not in WEAK_PASSCODES:
            return code


def qr_text(passcode, discriminator, discovery=DISCOVERY_BLE):
    """The content of the QR: 88 bits in base 38."""
    fields = [(0, 3), (VENDOR_ID, 16), (PRODUCT_ID, 16), (0, 2), (discovery, 8),
              (discriminator, 12), (passcode, 27), (0, 4)]
    number = shift = 0
    for value, bits in fields:
        number |= value << shift
        shift += bits
    data, text = number.to_bytes(11, "little"), "MT:"
    alphabet = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-."
    for start in range(0, len(data), 3):
        chunk = data[start:start + 3]
        value = int.from_bytes(chunk, "little")
        for _ in range({3: 5, 2: 4}[len(chunk)]):
            value, digit = divmod(value, 38)
            text += alphabet[digit]
    return text


def manual_code(passcode, discriminator, with_product=False):
    """The digits to type when there is no camera. The last one is a Verhoeff check digit.

    There are 11, or 21 with the vendor and the product. Google Home needs the 21 to add a light that
    is already on the WiFi.
    """
    short = discriminator >> 8
    digits = f"{with_product << 2 | short >> 2}"
    digits += f"{(short & 3) << 14 | passcode & 0x3FFF:05}{passcode >> 14:04}"
    if with_product:
        digits += f"{VENDOR_ID:05}{PRODUCT_ID:05}"

    def times(a, b):
        if a < 5:
            return (a + b) % 5 + 5 * (b >= 5)
        return (a - b) % 5 + 5 * (b < 5)

    check = 0
    for place, digit in enumerate(reversed(digits), 1):
        value = int(digit)
        for _ in range(place % 8):
            value = (1, 5, 7, 6, 2, 8, 3, 0, 9, 4)[value]
        check = times(check, value)
    code = digits + str((0, 4, 3, 2, 1, 5, 6, 7, 8, 9)[check])
    text = f"{code[:4]}-{code[4:7]}-{code[7:11]}"
    return f"{text}\n{code[11:16]}-{code[16:]}" if with_product else text


def qr_modules(text):
    """A version 2 QR with correction level M and mask 0, enough for the 22 characters of Matter."""
    size, data_words, check_words = 25, 28, 16
    alphabet = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:"
    bits = f"0010{len(text):09b}"
    for start in range(0, len(text), 2):
        pair = [alphabet.index(char) for char in text[start:start + 2]]
        bits += f"{pair[0] * 45 + pair[1]:011b}" if len(pair) == 2 else f"{pair[0]:06b}"
    bits += "0" * min(4, data_words * 8 - len(bits))
    bits += "0" * (-len(bits) % 8)
    words = [int(bits[i:i + 8], 2) for i in range(0, len(bits), 8)]
    assert len(words) <= data_words, "the text is too long"
    words += [(0xEC, 0x11)[i % 2] for i in range(data_words - len(words))]

    def multiply(a, b):
        product = 0
        while b:
            product ^= a if b & 1 else 0
            a, b = a << 1 ^ (0x11D if a & 0x80 else 0), b >> 1
        return product

    generator, root = [1], 1
    for _ in range(check_words):
        shifted = generator + [0]
        for i, value in enumerate(generator):
            shifted[i + 1] ^= multiply(value, root)
        generator, root = shifted, multiply(root, 2)
    rest = words + [0] * check_words
    for i in range(data_words):
        factor = rest[i]
        for j, value in enumerate(generator):
            rest[i + j] ^= multiply(value, factor)
    stream = "".join(f"{word:08b}" for word in words + rest[data_words:]) + "0" * 7

    grid = [[None] * size for _ in range(size)]
    for top, left in ((0, 0), (0, size - 7), (size - 7, 0)):
        for row in range(-1, 8):
            for column in range(-1, 8):
                if 0 <= top + row < size and 0 <= left + column < size:
                    ring = max(abs(row - 3), abs(column - 3))
                    grid[top + row][left + column] = ring in (0, 1, 3)
    for row in range(5):
        for column in range(5):
            grid[16 + row][16 + column] = max(abs(row - 2), abs(column - 2)) != 1
    for i in range(8, size - 8):
        grid[6][i] = grid[i][6] = i % 2 == 0
    # Level M with mask 0, with its own correction bits. The first one goes at the top of column 8.
    form = "101010000010010"
    first = [(8, 0), (8, 1), (8, 2), (8, 3), (8, 4), (8, 5), (8, 7), (8, 8), (7, 8), (5, 8),
             (4, 8), (3, 8), (2, 8), (1, 8), (0, 8)]
    second = [(size - 1 - i, 8) for i in range(7)] + [(8, size - 8 + i) for i in range(8)]
    for places in (first, second):
        for (row, column), bit in zip(places, form):
            grid[row][column] = bit == "1"
    grid[size - 8][8] = True

    position, upwards, column = 0, True, size - 1
    while column > 0:
        if column == 6:
            column -= 1
        for row in range(size - 1, -1, -1) if upwards else range(size):
            for x in (column, column - 1):
                if grid[row][x] is None:
                    grid[row][x] = (stream[position] == "1") ^ ((row + x) % 2 == 0)
                    position += 1
        upwards, column = not upwards, column - 2
    return grid


GLYPHS = {
    "0": ("111", "101", "101", "101", "111"), "1": ("010", "110", "010", "010", "111"),
    "2": ("111", "001", "111", "100", "111"), "3": ("111", "001", "111", "001", "111"),
    "4": ("101", "101", "111", "001", "001"), "5": ("111", "100", "111", "001", "111"),
    "6": ("111", "100", "111", "101", "111"), "7": ("111", "001", "001", "001", "001"),
    "8": ("111", "101", "111", "101", "111"), "9": ("111", "101", "111", "001", "111"),
    "-": ("000", "000", "111", "000", "000"),
}


def write_png(path, modules, code):
    """The QR with its margin, and below it the digits, ready to print."""
    scale, margin = 12, 4
    side = (len(modules) + 2 * margin) * scale
    lines = code.split("\n")
    dot = side // (max(map(len, lines)) * 4 + 6)
    pixels = [bytearray(b"\xff" * side) for _ in range(side + 7 * dot * len(lines) + scale)]

    def square(top, left, edge):
        for row in pixels[top:top + edge]:
            row[left:left + edge] = bytes(edge)

    for y, line in enumerate(modules):
        for x, dark in enumerate(line):
            if dark:
                square((y + margin) * scale, (x + margin) * scale, scale)
    for row, digits in enumerate(lines):
        left = (side - (len(digits) * 4 - 1) * dot) // 2
        for i, char in enumerate(digits):
            for y, line in enumerate(GLYPHS[char]):
                for x, mark in enumerate(line):
                    if mark == "1":
                        square(side + (row * 7 + y) * dot, left + (i * 4 + x) * dot, dot)

    def chunk(kind, data):
        checksum = zlib.crc32(kind + data)
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", checksum)

    header = struct.pack(">IIBBBBB", side, len(pixels), 8, 0, 0, 0, 0)
    raw = b"".join(b"\0" + row for row in pixels)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
                     + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def read_names(chip, mac):
    config = configparser.ConfigParser()
    config.read(ROOT / "firmware/identity.ini", encoding="utf-8")
    names = {key: config[chip][key].replace("{board}", mac[-6:].upper())
             for key in ("manufacturer", "model", "serial")}
    for key, value in names.items():
        if not 0 < len(value.encode()) <= 32:
            sys.exit(f"error: {key} in identity.ini must have 1 to 32 characters")
    return names


def read_mac(port):
    run = subprocess.run([sys.executable, "-m", "esptool", "--port", port, "read_mac"],
                         capture_output=True, text=True, check=False)
    found = re.search(r"MAC:\s*((?:[0-9a-f]{2}:){5}[0-9a-f]{2})", run.stdout)
    if run.returncode or not found:
        sys.exit(f"error: could not read the board:\n{run.stdout}{run.stderr}")
    return found[1].replace(":", "")


def read_wifi():
    """The network in private/wifi.env, by the names it has in the board."""
    lines = (ROOT / "private/wifi.env").read_text().splitlines()
    values = dict(line.split("=", 1) for line in lines if "=" in line and not line.startswith("#"))
    return {key.lower(): "".join(shlex.split(values[key])) for key in ("WIFI_SSID", "WIFI_PASS")}


def write_partition(path, names, code):
    rows = [("key", "type", "encoding", "value"), ("identity", "namespace", "", ""),
            *((key, "data", "string", value) for key, value in names.items()),
            ("passcode", "data", "u32", code["passcode"]),
            ("discriminator", "data", "u16", code["discriminator"])]
    with tempfile.TemporaryDirectory() as folder:
        table = Path(folder) / "identity.csv"
        with table.open("w", newline="", encoding="utf-8") as file:
            csv.writer(file).writerows(rows)
        subprocess.run([sys.executable, "-m", "esp_idf_nvs_partition_gen", "generate", str(table),
                        str(path), hex(PARTITION_SIZE)], check=True, stdout=subprocess.DEVNULL)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("chip", choices=("c3", "esp32", "s3"))
    parser.add_argument("port")
    parser.add_argument("--wifi", action="store_true",
                        help="add the network in private/wifi.env, to pair without BLE")
    args = parser.parse_args()

    mac = read_mac(args.port)
    names = read_names(args.chip, mac)
    os.umask(0o077)
    folder = ROOT / "private/boards"
    folder.mkdir(parents=True, exist_ok=True)
    board = folder / f"{args.chip}-{mac}"
    saved = board.with_suffix(".json")
    if saved.exists():
        code = json.loads(saved.read_text())
    else:
        code = {"passcode": new_passcode(), "discriminator": secrets.randbelow(4096)}
        saved.write_text(json.dumps(code))
    if args.wifi:
        names |= read_wifi()
        board = board.with_name(f"{board.name}-wifi")
    text = qr_text(**code, discovery=DISCOVERY_IP if args.wifi else DISCOVERY_BLE)
    number = manual_code(**code, with_product=args.wifi)
    write_png(board.with_suffix(".png"), qr_modules(text), number)
    write_partition(board.with_suffix(".bin"), names, code)
    print(f"QR to pair it: {board.with_suffix('.png').relative_to(ROOT)}", file=sys.stderr)
    print(board.with_suffix(".bin"))


if __name__ == "__main__":
    main()
