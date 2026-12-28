import json, subprocess, sys
PILOT = False  # the repeat of round A17/1
r = [dict(case="A", shard=s, rounds=3) for s in range(22)] + [dict(case="B", shard=s, rounds=3) for s in range(14)]
m = json.loads(subprocess.check_output([sys.executable, "review-1076b/mutate.py"]))
r = [dict(case="A", shard=s * 2 + 101, rounds=3) for s in range(20)]
m = ["none"]
if PILOT:
    r = [dict(case="A", shard=1, rounds=2), dict(case="B", shard=1, rounds=3), dict(case="B", shard=2, rounds=2)]
    m = m[1:]
print("rounds=" + json.dumps(r)); print("mutations=" + json.dumps(m))
