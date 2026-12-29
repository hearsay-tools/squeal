"""Compare release probe binaries on one idle CPU; run only on boat.dev."""

import csv
import os
import statistics
import subprocess
import sys

before, after = sys.argv[1:3]
samples = int(sys.argv[3]) if len(sys.argv) > 3 else 7
cpu = min(os.sched_getaffinity(0))
os.sched_setaffinity(0, {cpu})
print(f"# affinity={cpu}; samples={samples}; alternating AB/BA; milliseconds/call")
cases = [("shared", n) for n in [0, 1, 10, 100, 1000, 3000, 10000, 50000]]
cases += [("typical", 1000)]
cases += [(shape, 10000) for shape in ["projects", "heads", "duplicates", "conflicts", "pending"]]
writer = csv.writer(sys.stdout)
writer.writerow(["shape", "readers", "repeats", "before_ms", "after_ms", "speedup", "before_samples", "after_samples"])
for shape, n in cases:
    # Compare complete output, outside the measured interval, on each shape.
    env = dict(os.environ, RUNTIME_READERS_OUTPUT="1")
    commands = [[binary, shape, str(n)] for binary in [before, after]]
    outputs = [subprocess.check_output(cmd, env=env) for cmd in commands]
    assert outputs[0] == outputs[1], (shape, n, "output changed")
    repeats = 10000 if n <= 10 else 1000 if n <= 100 else 10 if n <= 3000 else 1
    times = [[], []]
    for sample in range(samples):
        for side in ([0, 1] if sample % 2 == 0 else [1, 0]):
            row = subprocess.check_output(commands[side] + [str(repeats)], text=True)
            times[side].append(float(row.strip().split(",")[3]))
    medians = [statistics.median(t) for t in times]
    writer.writerow([shape, n, repeats, *medians, medians[0] / medians[1], *times])
    sys.stdout.flush()
