"""State audit and stable takeover for completed randomized scenes."""
import json
from round2 import facts


def audit(s):
    row={'before':{r.name:facts(s,r) for r in s.roots}}
    row['settle']={r.name:s.cli(r,'status','--wait','30000','x.test.mjs','--json') for r in s.roots}
    row['settled_facts']={r.name:facts(s,r) for r in s.roots}
    before=len(s.events)
    row['stop']={r.name:s.cli(r,'stop') for r in s.roots}
    row['stopped']={r.name:facts(s,r) for r in s.roots}
    row['stable_start']={}
    row['stable_status']={}
    for root in s.roots:
        s.cmds[root]=s.stable
        row['stable_start'][root.name]=s.cli(root,'start')
        row['stable_status'][root.name]=s.cli(root,'status','--wait','30000','x.test.mjs','--json')
    s.until(lambda:False,seconds=.1)
    row['new_events']=s.events[before:]
    row['stable_extra_starts']=[e for e in row['new_events'] if e['kind']=='start']
    row['after']={r.name:facts(s,r) for r in s.roots}
    return row
