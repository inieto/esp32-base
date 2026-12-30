#!/usr/bin/env python3
"""Prepares the identity of a board: its names, and codes of its own with their QR.

The codes are random and made only once per board, so a printed QR stays valid. Everything goes to
private/boards/, which git ignores: whoever has the codes can pair the board or set it up.
It needs an active ESP-IDF environment. Prints the path of the image for the `identity` partition.
"""
import argparse
import configparser
import csv
import html
import ipaddress
import json
import os
import re
import secrets
import struct
import subprocess
import sys
import tempfile
import textwrap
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


def new_words(count):
    """A password that is easy to type, such as `Auto Lemon House Slow`. Each word adds 11 bits."""
    # The English list of BIP 39, 2048 words: github.com/bitcoin/bips/tree/master/bip-0039
    words = (ROOT / "tools/words.txt").read_text().split()
    return " ".join(secrets.choice(words).capitalize() for _ in range(count))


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


def wifi_text(name, password):
    """The content of a QR that puts a phone in a network."""
    def escape(value):
        return re.sub(r'([\\;,:"])', r"\\\1", value)
    if password is None:
        return f"WIFI:T:nopass;S:{escape(name)};;"
    return f"WIFI:T:WPA;S:{escape(name)};P:{escape(password)};;"


def qr_modules(text):
    """A QR with mask 0: version 2-M for the codes of Matter, or 5-L for up to 106 bytes of text."""
    alphabet = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:"
    if len(text) <= 38 and set(text) <= set(alphabet):
        size, data_words, check_words, form = 25, 28, 16, "101010000010010"
        bits = f"0010{len(text):09b}"
        for start in range(0, len(text), 2):
            pair = [alphabet.index(char) for char in text[start:start + 2]]
            bits += f"{pair[0] * 45 + pair[1]:011b}" if len(pair) == 2 else f"{pair[0]:06b}"
    else:
        size, data_words, check_words, form = 37, 108, 26, "111011111000100"
        data = text.encode()
        bits = f"0100{len(data):08b}" + "".join(f"{byte:08b}" for byte in data)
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
            grid[size - 9 + row][size - 9 + column] = max(abs(row - 2), abs(column - 2)) != 1
    for i in range(8, size - 8):
        grid[6][i] = grid[i][6] = i % 2 == 0
    # `form` is the level and the mask. Its first bit goes at the top of column 8.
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
    config = read_config(chip, mac)
    if config["wifi_power"] not in map(str, range(2, 21)):
        sys.exit("error: wifi_power in identity.ini must be 2 to 20")
    names = {key: checked(config, key) for key in ("manufacturer", "model", "serial")}
    return names | {"wifi_power": int(config["wifi_power"])}


def read_config(chip, mac):
    config = configparser.ConfigParser()
    config.read(ROOT / "firmware/identity.ini", encoding="utf-8")
    return {key: value.replace("{board}", mac[-6:].upper()) for key, value in config[chip].items()}


def checked(config, key):
    if not 0 < len(config[key].encode()) <= 32:
        sys.exit(f"error: {key} in identity.ini must have 1 to 32 characters")
    return config[key]


def read_setup(config, saved):
    """The network that the board creates to be set up. It keeps its password in `saved`."""
    try:
        address = ipaddress.IPv4Address(config["setup_address"])
    except ValueError as error:
        sys.exit(f"error: setup_address in identity.ini: {error}")
    # The board gives phones the addresses that follow its own.
    if not address.is_private or not 1 <= int(address) & 0xFF <= 200:
        sys.exit("error: setup_address in identity.ini must be private and end in 1 to 200")
    setup = {"setup_name": checked(config, "setup_name"), "setup_addr": int(address)}
    if config["setup_password"] == "words":
        count = config["setup_words"]
        if count not in ("3", "4", "5", "6"):
            sys.exit("error: setup_words in identity.ini must be 3 to 6")
        if len(saved.get("setup_pass", "").split()) != int(count):
            saved["setup_pass"] = new_words(int(count))
        setup["setup_pass"] = saved["setup_pass"]
    elif config["setup_password"] != "open":
        sys.exit("error: setup_password in identity.ini must be words or open")
    return setup


# The light colors and the icon of the setup page, crates/adapters-idf/src/portal.html.
LABEL_STYLE = """
text { font-family: Inter, system-ui, sans-serif; fill: #0f172a }
.quiet { fill: #526077 }
.value { font-family: ui-monospace, Menlo, Consolas, monospace; font-weight: 600 }
.number { font-weight: 700; fill: #0b63b8; text-anchor: middle }
.card { fill: #fff; stroke: #cfd9e6 }
.tile { fill: #d9ecfe }
.soft { fill: #e8eef6 }
.icon { fill: none; stroke: #0b63b8; stroke-width: 2.4; stroke-linecap: round }
"""
WIFI_ICON = "M2.5 9.5a14 14 0 0 1 19 0M6 13.3a9 9 0 0 1 12 0M9.4 17a4.2 4.2 0 0 1 5.2 0M12 20h.01"


def write_label(path, model, setup, digits=None):
    """What to print for the board: the QR of its network, and the steps to set it up.

    There is no QR to pair it: without BLE it only works after the WiFi, and people would scan it first.
    """
    def text(x, y, line, width, size=14, kind=""):
        # A letter takes about 0.6 of its height: a long name gets a smaller one.
        size = min(size, width / (0.6 * len(line)))
        return (f'<text x="{x}" y="{y}" class="{kind}" style="font-size:{size:.1f}px">'
                f"{html.escape(line)}</text>")

    name, password = setup["setup_name"], setup.get("setup_pass")
    # Each step, and what to copy in it.
    steps = [("Escanear el QR o conectarse a la red:",
              [("Red", name), ("Contraseña", password) if password else ("Sin contraseña", "")]),
             ("Abrir en el navegador:",
              [("", f"http://{ipaddress.IPv4Address(setup['setup_addr'])}")]),
             ("Ingresar credenciales WiFi con acceso a internet", [])]
    if digits:
        steps.append(("Para vincular su dispositivo con Google Home, ingresar el siguiente código Matter:",
                      [("", digits.replace("\n", "-"))]))
    rows, y = "", 184
    for number, (what, values) in enumerate(steps, 1):
        if number > 1:
            rows += f'<path d="M20 {y}h380" stroke="#cfd9e6"/>'
        rows += f'<circle cx="45" cy="{y + 23}" r="11" class="tile"/>'
        rows += text(45, y + 27.5, str(number), 22, 13, "number")
        for line in textwrap.wrap(what, 50):
            rows += text(66, y + 27.5, line, 400, 13)
            y += 18
        y += 28
        if values:
            height = 24 * len(values) + 10
            rows += f'<rect x="66" y="{y - 6}" width="320" height="{height}" rx="10" class="soft"/>'
            for title, value in values:
                y += 24
                left = 158 if title and value else 78
                rows += text(78, y - 7, title, 300, 13, "quiet") if title else ""
                rows += text(left, y - 7, value, 376 - left, 16, "value") if value else ""
            y += 14
    modules = qr_modules(wifi_text(name, password))
    squares = "".join(f"M{column} {row}h1v1h-1z" for row, line in enumerate(modules)
                      for column, dark in enumerate(line) if dark)
    # The card leaves the four empty squares that a QR needs around it.
    scale = 144 / (len(modules) + 8)
    path.write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 420 {y + 20}" width="420">'
        f'<style>{LABEL_STYLE}</style><rect width="100%" height="100%" fill="#fff"/>'
        '<rect x="20" y="28" width="56" height="56" rx="16" class="tile"/>'
        f'<path d="{WIFI_ICON}" class="icon" transform="translate(32 40) scale(1.333)"/>'
        f'<g font-weight="700">{text(20, 118, "Configuración WiFi", 226, 21)}</g>'
        f'{text(20, 140, model, 220, 14, "quiet")}'
        '<rect x="256" y="20" width="144" height="144" rx="14" class="card"/>'
        f'<path d="{squares}" fill="#0f172a" shape-rendering="crispEdges" '
        f'transform="translate({256 + 4 * scale:.2f} {20 + 4 * scale:.2f}) scale({scale:.3f})"/>'
        f'<rect x="20" y="184" width="380" height="{y - 184}" rx="14" class="card"/>{rows}</svg>\n',
        encoding="utf-8")


def read_mac(port):
    run = subprocess.run([sys.executable, "-m", "esptool", "--port", port, "read_mac"],
                         capture_output=True, text=True, check=False)
    found = re.search(r"MAC:\s*((?:[0-9a-f]{2}:){5}[0-9a-f]{2})", run.stdout)
    if run.returncode or not found:
        sys.exit(f"error: could not read the board:\n{run.stdout}{run.stderr}")
    return found[1].replace(":", "")


def write_partition(path, values):
    kinds = {"passcode": "u32", "discriminator": "u16", "setup_addr": "u32",
             "wifi_power": "u8"}
    rows = [("key", "type", "encoding", "value"), ("identity", "namespace", "", ""),
            *((key, "data", kinds.get(key, "string"), value) for key, value in values.items())]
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
    parser.add_argument("kind", choices=("setup", "matter", "matter-ble"),
                        help="with a setup page, with the page and Matter, or Matter over BLE")
    args = parser.parse_args()

    mac = read_mac(args.port)
    values = read_names(args.chip, mac)
    os.umask(0o077)
    folder = ROOT / "private/boards"
    folder.mkdir(parents=True, exist_ok=True)
    board = folder / f"{args.chip}-{mac}"
    file = board.with_suffix(".json")
    saved = json.loads(file.read_text()) if file.exists() else {}
    before = dict(saved)
    pairing = None
    if args.kind != "setup":
        if "passcode" not in saved:
            saved |= {"passcode": new_passcode(), "discriminator": secrets.randbelow(4096)}
        code = {key: saved[key] for key in ("passcode", "discriminator")}
        values |= code
        over_wifi = args.kind == "matter"
        pairing = (qr_text(**code, discovery=DISCOVERY_IP if over_wifi else DISCOVERY_BLE),
                   manual_code(**code, with_product=over_wifi))
    if args.kind == "matter-ble":
        label = board.with_suffix(".png")
        write_png(label, qr_modules(pairing[0]), pairing[1])
    else:
        setup = read_setup(read_config(args.chip, mac), saved)
        values |= setup
        if pairing:
            # For the setup page, which copies it.
            values["pair_code"] = re.sub(r"\D", "", pairing[1])
        board = board.with_name(f"{board.name}-{args.kind}")
        label = board.with_suffix(".svg")
        write_label(label, values["model"], setup, pairing and pairing[1])
    if saved != before:
        file.write_text(json.dumps(saved))
    write_partition(board.with_suffix(".bin"), values)
    print(f"its label, with the QR: {label.relative_to(ROOT)}", file=sys.stderr)
    print(board.with_suffix(".bin"))


if __name__ == "__main__":
    main()
