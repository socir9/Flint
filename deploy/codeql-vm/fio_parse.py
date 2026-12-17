#!/usr/bin/env python3
"""Parse fio JSON output files into numeric CSV fields.

Usage: fio_parse.py <dir-with-f1.json..f4.json>
Prints: seq_read_mb,seq_write_mb,rand_read_iops,rand_write_iops,rand_read_lat_us,rand_write_lat_us
Exits non-zero if any job is missing or reported an error.
"""
import json
import os
import sys


def metric(path, index):
    with open(path, encoding="utf-8") as handle:
        data = json.load(handle)
    job = data["jobs"][index]
    if job.get("error"):
        raise SystemExit(f"{path}: fio error {job['error']}")
    read, write = job["read"], job["write"]
    side = read if (read["bw_bytes"] or read["iops"]) else write
    mb = side["bw_bytes"] / 1048576
    iops = side["iops"]
    lat = side["clat_ns"]["percentile"]["99.000000"] / 1000
    return mb, iops, lat


def main():
    directory = sys.argv[1]
    values = []
    for name in ("f1.json", "f2.json", "f3.json", "f4.json"):
        path = os.path.join(directory, name)
        if not os.path.exists(path):
            raise SystemExit(f"missing {path}")
        values.append(metric(path, 0))
    seq_read, seq_write = values[0][0], values[1][0]
    rand_read_iops, rand_write_iops = values[2][1], values[3][1]
    rand_read_lat, rand_write_lat = values[2][2], values[3][2]
    print(
        f"{seq_read:.2f},{seq_write:.2f},{rand_read_iops:.0f},"
        f"{rand_write_iops:.0f},{rand_read_lat:.0f},{rand_write_lat:.0f}"
    )


if __name__ == "__main__":
    main()
