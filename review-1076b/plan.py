import json, subprocess, sys
PILOT = True
r = [dict(case="A", shard=s, rounds=3) for s in range(22)] + [dict(case="B", shard=s, rounds=4) for s in range(12)]
m = json.loads(subprocess.check_output([sys.executable, "review-1076b/mutate.py"]))
if PILOT:
    r = [dict(case="A", shard=0, rounds=3), dict(case="B", shard=1, rounds=5)]
    m = ["none"]
print("rounds=" + json.dumps(r)); print("mutations=" + json.dumps(m))
