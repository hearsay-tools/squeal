"""Unwrapped starts: alternate base/head/stable, observe beside and after start."""
import json
import os
import statistics
import traceback

import probe
from probe import Fixture, GROUP, OUT, PHASE, ROWS, SIDES, parsed, save


fixtures = []
layouts = ['symlink', 'real'] if GROUP == 'all' else [GROUP]
count = 2 if PHASE == 'pilot' else 50
try:
    for layout in layouts:
        probe.VARIANT = layout
        for mode in ['edited', 'unchanged']:
            fixtures = [Fixture(side, regular=layout == 'real') for side in SIDES + ['stable']]
            if mode == 'unchanged':
                for f in fixtures:
                    f.clean_setup()
            for n in range(count):
                for f in fixtures:
                    if mode == 'edited':
                        f.round('ordinary', n)
                    else:
                        f.clean_round(n)
            for f in fixtures:
                f.close()
except Exception as e:
    save(dict(type='error', error=str(e), error_trace=traceback.format_exc()))
finally:
    for f in fixtures:
        f.close()

edits = [r for r in ROWS if r['type'] == 'edit']
clean = [r for r in ROWS if r['type'] == 'unchanged']
errors = [r for r in ROWS if r['type'] == 'error']
expected = len(layouts) * count * 2 * 3
figures = {}
for layout in layouts:
    for side in SIDES + ['stable']:
        changed = [r for r in edits if r['side'] == side and r['module_layout'] == layout]
        unchanged = [r for r in clean if r['side'] == side and r['module_layout'] == layout]
        timings = {}
        for command in ['start', 'status']:
            times = sorted(r[command]['seconds'] for r in unchanged)
            timings[command] = dict(n=len(times), median=statistics.median(times) if times else None,
                                   p95=times[min(len(times)-1, int(.95*len(times)))] if times else None)
        figures[side+'-'+layout] = dict(edited=len(changed), unchanged=len(unchanged),
            changed_wrong=sum(r['wrong_current_pass'] for r in changed),
            beside_wrong=sum(probe.stale_pass(r['beside']) for r in changed),
            after_wrong=sum(probe.stale_pass(r['start']) or any(probe.stale_pass(c) for c in r['statuses']) for r in changed),
            settled_wrong=sum(r['settled_wrong'] for r in changed),
            immediate_unknown=sum(not r['match'] for r in unchanged),
            recovery_failures=sum(not r['recovered'] for r in unchanged),
            reruns=sum(r['end_executions'] != r['expected_executions'] or r['end_snapshot']['runs'] != r['expected_runs'] for r in unchanged),
            recovery_seconds=[r['recovery_seconds'] for r in unchanged], timings=timings,
            reasons=[parsed(r['immediate_json']).get('outstanding') for r in unchanged if not r['match']])
head_wrong = [r for r in edits if r['side'] == 'head' and (r['wrong_current_pass'] or r['settled_wrong'])]
bad_oracles = [r for r in edits if not r['oracle_ok']]
complete = len(edits) + len(clean) == expected and all(v['edited'] == v['unchanged'] == count for v in figures.values())
summary = dict(type='natural-comparison', expected=expected, observed=len(edits)+len(clean), complete=complete,
               errors=len(errors), head_wrong=len(head_wrong), bad_oracles=len(bad_oracles), figures=figures)
summary['match'] = complete and not errors and not head_wrong and not bad_oracles
save(summary)
(OUT / 'summary.json').write_text(json.dumps(summary, indent=2))
raise SystemExit(0 if summary['match'] else 1)
