"""aligned.py <edits json> <procs json>: what ran from each edit to its message."""
import json,re,sys
r=json.load(open(sys.argv[1])); P=json.load(open(sys.argv[2]))
for e in r["edits"]:
    a=e["at"]; b=a+(e["told"] or 9999); print(f"EDIT {'breaks' if e['broken'] else 'fixes'} told {e['told']}")
    for p in sorted(P,key=lambda p:p["from_"]):
        if p["from_"]<a-5 or p["from_"]>b: continue
        c=re.sub(r"/home/user/[^ ]*/","",p["cmd"][-1] if p["cmd"] else "?")
        if "hook" in c: continue
        print(f"  +{p['from_']-a:5.0f} to +{p['to']-a:5.0f} cpu {p['cpu']:5} kids {p['kids']:4} nice {p['nice']:>2} {p['ppid']}>{p['pid']} {c[:150]}")
