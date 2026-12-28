import json
# the jobs of run 52312235341 in which 66526a2f10 lost a test, with the same steps
bad = [101, 109, 111, 113, 115, 117, 121, 125, 127, 129, 131, 135, 137]
r = [dict(case="A", shard=s, rounds=3, kinds="back", who="new") for s in bad]
print("rounds=" + json.dumps(r)); print('mutations=["none"]')
