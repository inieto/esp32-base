#!/usr/bin/env python3
"""Measures over the network how fast the web server of the `mqtt` probe answers."""
import argparse
import http.client
import statistics
import time
from concurrent.futures import ThreadPoolExecutor

MEGABYTE = 1024 * 1024
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("address")
parser.add_argument("--rounds", type=int, default=60)
args = parser.parse_args()


def request(method, path, body=None):
    """Returns the seconds it took, with a new connection, and the bytes received."""
    start = time.monotonic()
    connection = http.client.HTTPConnection(args.address, timeout=30)
    connection.request(method, path, body)
    size = len(connection.getresponse().read())
    connection.close()
    return time.monotonic() - start, size


def pages(count, parallel):
    with ThreadPoolExecutor(parallel) as pool:
        results = list(pool.map(lambda _: request("GET", "/"), range(count)))
    assert all(size == 8192 for _, size in results), "incomplete page"
    times = sorted(seconds * 1000 for seconds, _ in results)
    return f"{statistics.median(times):.0f},{times[int(len(times) * 0.95)]:.0f}"


print("SPEED,page ms (median,95%)," + pages(args.rounds, 1))
print("SPEED,page ms with 3 at once (median,95%)," + pages(args.rounds, 3))
for name, method, path, body in (
    ("download", "GET", "/download", None),
    ("upload", "POST", "/upload", bytes(MEGABYTE)),
):
    speeds = []
    for _ in range(3):
        seconds, size = request(method, path, body)
        assert body or size == MEGABYTE, "incomplete download"
        speeds.append(MEGABYTE / 1024 / seconds)
    print(f"SPEED,{name} KiB/s," + ",".join(f"{speed:.0f}" for speed in speeds))
