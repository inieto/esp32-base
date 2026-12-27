#!/usr/bin/env python3
"""Resets a board and prints its console until a text appears or the time runs out.

It needs pyserial, which an active ESP-IDF environment has.
"""
import argparse
import sys
import time

import serial

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("port")
parser.add_argument("--until", help="stop after a line with this text")
parser.add_argument("--seconds", type=float, default=60)
args = parser.parse_args()

console = serial.Serial()
console.port, console.baudrate, console.timeout = args.port, 115200, 0.5
console.dtr = console.rts = False
console.open()
console.rts = True
time.sleep(0.1)
console.reset_input_buffer()
console.rts = False

end = time.monotonic() + args.seconds
while time.monotonic() < end:
    line = console.readline().decode("utf-8", "replace").rstrip()
    if line:
        print(line, flush=True)
    if args.until and args.until in line:
        sys.exit(0)
sys.exit(1 if args.until else 0)
