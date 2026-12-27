#!/usr/bin/env python3
"""Fails if a firmware image leaves less than 15 % free in the smallest app partition.

Usage: check_size.py IMAGE.bin partitions.csv
"""
import os
import sys

MIN_FREE = 0.15


def smallest_app_partition(path):
    sizes = []
    with open(path) as f:
        for line in f:
            fields = [x.strip() for x in line.split("#")[0].split(",")]
            if len(fields) >= 5 and fields[1] == "app":
                sizes.append(int(fields[4], 0))
    return min(sizes)


def main():
    size = os.path.getsize(sys.argv[1])
    partition = smallest_app_partition(sys.argv[2])
    free = 1 - size / partition
    print(f"image {size / 1024:.0f} of {partition / 1024:.0f} KiB, {free:.0%} free")
    if free < MIN_FREE:
        sys.exit(f"error: less than {MIN_FREE:.0%} free")


if __name__ == "__main__":
    main()
