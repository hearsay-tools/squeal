#!/usr/bin/env python3
"""run-tests.py <label> <minutes> <cargo test arguments...>: one macOS test part.

Runs `cargo test` with the arguments, goes on after a test that hangs, then runs each
failed test alone three times. Writes out/<label>.log and out/<label>.md.
"""
import collections, os, re, select, signal, subprocess, sys, time

label, minutes, args = sys.argv[1], float(sys.argv[2]), sys.argv[3:]
QUIET = 420  # seconds without output: the test under way hangs
end = time.time() + minutes * 60
os.makedirs("out", exist_ok=True)
log = open(f"out/{label}.log", "ab")
split = args.index("--") if "--" in args else len(args)
cargo, harness = args[:split], args[split + 1:]
CLEAN = re.compile(r"\x1b\[[0-9;]*m")


def run(extra, quiet=QUIET, echo=True):
    p = subprocess.Popen(["cargo", "test", *cargo, "--no-fail-fast", "--", *harness, *extra],
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
    text, last, state = b"", time.time(), "ended"
    while True:
        if select.select([p.stdout], [], [], 5)[0]:
            b = os.read(p.stdout.fileno(), 65536)
            if not b:
                break
            text += b; last = time.time(); log.write(b); log.flush()
            if echo:
                sys.stdout.buffer.write(b); sys.stdout.flush()
        elif time.time() - last > quiet or time.time() > end:
            state = "hang" if time.time() - last > quiet else "out of time"
            subprocess.run("ps -axo pid,ppid,etime,command | cut -c1-200 | tail -60", shell=True, stdout=log)
            os.killpg(p.pid, signal.SIGKILL)
            break
        elif p.poll() is not None and time.time() - last > 20:
            break  # a process that the tests left holds the pipe
    try: code = p.wait(20)
    except subprocess.TimeoutExpired: code = None
    return CLEAN.sub("", text.decode("utf8", "replace")), state, code


results, times, notes, skip = {}, [], [], []
for attempt in range(6):
    t = time.time()
    text, state, code = run(skip)
    for name, res in re.findall(r"^test (\S+)(?: - should panic)? \.\.\. (?:.*?)(ok|FAILED|ignored)\b", text, re.M | re.S):
        if not (name in results and results[name] == "FAILED"):
            results[name] = res
    # The name whose result a child's output cut off.
    for block in re.findall(r"^failures:\n((?:    \S+\n)+)", text, re.M):
        for name in block.split():
            results[name] = "FAILED"
    if state == "ended":
        break
    under = re.findall(r"^test (\S+) \.\.\. ", text, re.M)
    under = under[-1] if under else "?"
    notes.append(f"{state} in or after `{under}`")
    results[under] = "HANG"
    if state == "out of time" or under == "?":
        break
    skip = [x for n in results if results[n] != "FAILED" for x in ("--skip", n)]
bad = [n for n, r in results.items() if r in ("FAILED", "HANG")]
again = {}
for name in bad:
    again[name] = []
    for _ in range(3):
        if time.time() > end - 60:
            again[name].append("-"); continue
        text, state, code = run(["--exact", name], quiet=240, echo=False)
        ran = re.search(r"([1-9]\d*) passed", text)
        again[name].append("hang" if state != "ended" else "pass" if code == 0 and ran else "FAIL")
c = collections.Counter(results.values())
with open(f"out/{label}.md", "w") as f:
    f.write(f"### {label}: {c['ok']} passed, {c['FAILED']} failed, {c['HANG']} hung, {c['ignored']} ignored; exit {code}\n\n")
    for n in notes: f.write(f"- {n}\n")
    for n in bad: f.write(f"- `{n}` {results[n]}; alone: {', '.join(again[n])}\n")
print(open(f"out/{label}.md").read())
if os.environ.get("GITHUB_STEP_SUMMARY"):
    open(os.environ["GITHUB_STEP_SUMMARY"], "a").write(open(f"out/{label}.md").read())
