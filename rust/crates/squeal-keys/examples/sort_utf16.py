"""Interleave two release example binaries; emit raw CSV and a median table.

python3 sort_utf16.py /path/to/before /path/to/after > raw.csv
Run on an isolated CPU: taskset -c 0 python3 ...
"""

import csv
import statistics
import subprocess
import sys

cases = [("ascii", size) for size in (0, 1, 2, 10, 100, 1300, 2550, 10000, 100000)]
cases += [(case, size) for case in ("unicode", "late-unicode", "sorted", "reverse", "duplicates", "long")
          for size in (10, 2550, 100000)]
if len(sys.argv) > 3:
    cases = [(case, size) for case, size in cases if case in sys.argv[3:]]
writer = csv.writer(sys.stdout)
writer.writerow(("case", "size", "mode", "sample", "version", "ns"))
results = {}
for case, size in cases:
    iterations = min(10000, max(5, 30000 // max(1, size)))
    # Warm both binaries and their allocator before collecting nine samples.
    for binary in sys.argv[1:3]:
        subprocess.run([binary, case, str(size), "1"], check=True, stdout=subprocess.DEVNULL)
    for sample in range(9):
        for version in ((0, 1) if sample % 2 == 0 else (1, 0)):
            output = subprocess.check_output(
                [sys.argv[version + 1], case, str(size), str(iterations)], text=True)
            for line in output.splitlines():
                _, _, mode, ns = line.split("\t")
                writer.writerow((case, size, mode, sample, ("before", "after")[version], ns))
                results.setdefault((case, size, mode, version), []).append(float(ns))
    sys.stdout.flush()

print("case\tsize\tmode\tbefore_ns\tafter_ns\tspeedup", file=sys.stderr)
for case, size in cases:
    for mode in ("sort", "unique"):
        before, after = [statistics.median(results[case, size, mode, v]) for v in (0, 1)]
        print(f"{case}\t{size}\t{mode}\t{before:.3f}\t{after:.3f}\t{before / after:.3f}", file=sys.stderr)
