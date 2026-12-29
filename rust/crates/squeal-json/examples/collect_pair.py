"""Run release drivers in alternating order on one CPU; print every raw sample."""
import subprocess
import sys

directory = sys.argv[1]
samples = int(sys.argv[2]) if len(sys.argv) > 2 else 7
cases = [(mode, n, n) for mode in ("collect", "oxlint")
         for n in (0, 1, 3, 8, 16, 32, 33, 64, 127, 128, 129, 256, 1_000, 5_000, 20_000)]
cases += [(mode, n, n) for mode in ("numeric", "unknown")
          for n in (32, 33, 64, 127, 128, 129, 256, 1_000, 20_000)]
cases += [("collect", 20_000, n) for n in (1, 16, 32, 33, 128, 129)]
cases += [(mode, 20_000, 20_000)
          for mode in ("write", "parse", "write_control", "parse_control")]
print("sample,version,operation,n,distinct,bytes,iterations,ms", flush=True)
for sample in range(samples):
    versions = ("before", "after") if sample % 2 == 0 else ("after", "before")
    for mode, n, distinct in cases:
        for version in versions:
            line = subprocess.check_output(
                ["taskset", "-c", "0", f"{directory}/{version}", mode, str(n), str(distinct)],
                text=True,
            ).strip()
            print(f"{sample},{version},{line}", flush=True)
