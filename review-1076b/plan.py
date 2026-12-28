import json
new = ["back-own,back,again", "back-own,wide,three"]
r = [dict(case="A", shard=201 + 2 * s, rounds=3, kinds=new[s % 2], who="new") for s in range(8)]
r += [dict(case="A", shard=301 + 2 * s, rounds=3, kinds="back-own", who="old") for s in range(4)]
print("rounds=" + json.dumps(r)); print('mutations=["none"]')
