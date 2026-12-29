#!/usr/bin/env python3
"""Run release probes alternately on one CPU; print CSV, checking output parity.
Usage: children-pair.py BEFORE AFTER EMPTY_ROOT > pairs.csv
"""
import csv
import io
import os
import subprocess
import sys

before, after, root = sys.argv[1:]
warm = os.environ.get("CHILDREN_WARM") == "1"
cpu = str(min(os.sched_getaffinity(0)))
writer = csv.writer(sys.stdout)
writer.writerow(['version', 'pair', 'mode', 'shape', 'n', 'iterations',
                 'ns_per_call', 'output_len', 'checksum'])
for mode in ['below', 'command']:
    for shape in ['siblings', 'typical', 'chain']:
        for n in [0, 10, 100, 1000, 10000, 50000]:
            if mode == 'command' and shape == 'chain' and n > 1000:
                continue
            iterations = 100 if n <= 100 else 10 if n <= 1000 else 1
            expected = None
            for pair in range(7):
                order = [('before', before), ('after', after)]
                if pair % 2:
                    order.reverse()
                for version, binary in order:
                    result = subprocess.run(
                        ['taskset', '-c', cpu, binary, mode, shape, str(n),
                         '2' if warm else '1', str(iterations), root],
                        check=True, text=True, capture_output=True)
                    rows = list(csv.reader(io.StringIO(result.stdout)))
                    assert len(rows) == (3 if warm else 2), result.stdout
                    row = rows[-1]
                    signature = row[-2:]
                    if expected is None:
                        expected = signature
                    assert signature == expected, (mode, shape, n, expected, signature)
                    writer.writerow([version, pair, *row])
                    sys.stdout.flush()
