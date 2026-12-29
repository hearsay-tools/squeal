#!/usr/bin/env python3
"""Interleave two release harness binaries; print every sample as CSV."""
import argparse
import csv
import io
import os
import subprocess
import sys

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("before")
parser.add_argument("after")
parser.add_argument("pairs", type=int)
parser.add_argument("--scales", nargs="+", default=["0:0", "10:10", "1000:100", "2550:1300"])
parser.add_argument("--modes", nargs="+", default=["valid", "dry", "early", "late", "carry", "key", "parse"])
args = parser.parse_args()
before, after = map(os.path.abspath, [args.before, args.after])
pairs = args.pairs
writer = csv.writer(sys.stdout)
writer.writerow(["version", "pair", "mode", "files", "paths", "bundle_bytes", "elapsed_ns"])
for scale in args.scales:
    files, paths = map(int, scale.split(":"))
    for mode in args.modes:
        # Warm each operation/binary once; never include warmups in the samples.
        for binary in [before, after]:
            subprocess.run([binary, str(files), str(paths), mode, "1"],
                           check=True, stdout=subprocess.DEVNULL)
        for pair in range(pairs):
            order = [("before", before), ("after", after)]
            if pair % 2:
                order.reverse()
            for version, binary in order:
                result = subprocess.run([binary, str(files), str(paths), mode, "1"],
                                        check=True, capture_output=True, text=True)
                rows = list(csv.DictReader(io.StringIO(result.stdout)))
                assert len(rows) == 1, result.stdout
                row = rows[0]
                writer.writerow([version, pair, mode, files, paths,
                                 row["bundle_bytes"], row["elapsed_ns"]])
                sys.stdout.flush()
