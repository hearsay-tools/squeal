"""repeat.py <binary> <rounds>: one test alone, then beside its group as CI runs it."""
import os, re, signal, statistics, subprocess, sys, time
binary, rounds = sys.argv[1], int(sys.argv[2])
NAME = "walks_again::an_edit_beside_an_open_run_loses_neither"
env = dict(os.environ, RUSTC_BOOTSTRAP="1")
tail = ["--ignored", "--test-threads=2", "-Zunstable-options", "--report-time"]
line = re.compile(re.escape(NAME) + r" \.\.\. (ok|FAILED) <([\d.]+)s>")

def run(args):
    p = subprocess.Popen([binary, *args, *tail], env=env, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT, text=True, start_new_session=True)
    seen, out = None, []
    for text in p.stdout:
        out.append(text)
        m = line.search(text)
        if m:
            seen = (m[1], float(m[2]))
            if m[1] == "ok" and args[0] != "--exact":
                os.killpg(p.pid, signal.SIGKILL)  # The rest of the group starts after this test.
                break
    p.stdout.close() if seen and seen[0] == "ok" else None
    p.wait()
    if not seen or seen[0] != "ok":
        print("".join(out)[-6000:])
    return seen or ("NO RESULT", 0.0)

all_ = {"alone": [], "beside": []}
for n in range(rounds):
    for how, args in (("alone", ["--exact", NAME]), ("beside", ["walks_again::"])):
        began = time.time()
        end, took = run(args)
        all_[how].append((end, took))
        load = os.getloadavg()[0]
        print(f"ROUND {n + 1} {how} {end} {took:.1f} s (command {time.time() - began:.0f} s, load {load:.1f})", flush=True)
for how, got in all_.items():
    t = sorted(x[1] for x in got)
    bad = sum(x[0] != "ok" for x in got)
    print(f"SUM {how}: {len(got)} runs, {bad} not ok, median {statistics.median(t):.1f} s, {t[0]:.1f} to {t[-1]:.1f} s")
