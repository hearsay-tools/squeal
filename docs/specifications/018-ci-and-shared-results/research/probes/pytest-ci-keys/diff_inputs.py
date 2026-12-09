# Throwaway: prints the leaves two inputs.py dumps differ in. Usage: python3 diff_inputs.py a.json b.json
import json, sys
a, b = (json.load(open(p)) for p in sys.argv[1:3])
def flat(x, p=""):
    if isinstance(x, dict):
        o = {}
        for k, v in x.items(): o.update(flat(v, f"{p}.{k}" if p else k))
        return o
    if isinstance(x, list) and p.endswith("siteEntries"):
        return {f"{p}[{e}]": True for e in x}
    return {p: x}
fa, fb = flat(a), flat(b)
diff = [k for k in sorted(set(fa) | set(fb)) if fa.get(k) != fb.get(k)]
print("equal" if not diff else "")
for k in diff:
    s = lambda v: "-" if v is None else str(v).replace("\n", "\\n")[:110]
    print(f"  {k}: A={s(fa.get(k))} | B={s(fb.get(k))}")
