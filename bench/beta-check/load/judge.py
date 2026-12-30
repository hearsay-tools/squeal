"""The verdict: judge.py <folder with result files> [--expect <step>,<step>]

Compares the candidate with stable, step by step, and prints the beta before it beside them. A result file is what
run.py writes, with the label `candidate`, `previous` or `stable`; there may be several of each.
Exit 0 green, 1 red, 2 no verdict: a run is missing, damaged or measured nothing. A fault that the good runs show stays red.
With --expect, 0 when exactly these steps are red: the proof that the check works."""
import argparse, collections, json, re, sys
from pathlib import Path

RATIO = 3             # Counts repeat within a few percent between runs. The faults people met were 5 to 100 times stable.
# Rows have no floor: in five runs stable's differed by less than 1.7 times in every step.
# Every version looks at its worktrees now and then, and a step can have such looks in it or not. In six runs of beta.256
# the same step had 23 or 59 child processes, 17 or 37, 24 or 44; of one command that stable has too up to 4 more.
# It starts up to 16 more `sh`, which the betas call for the other machine.
LOOKS, LOOK = 36, collections.defaultdict(lambda: 4, sh=16)
CPU_RUNS = 3          # Processor time varies with the runner's machine. It is judged only when this many runs of each agree.
CPU_FLOOR = 5         # seconds in a step
LINTER = 'node oxlint' # Its starts depend on the files to lint, not on how often the agent saves meanwhile.
LABELS = ('stable', 'previous', 'candidate')
STEPS = ('start', 'rest', 'edit', 'break', 'repair', 'lint', 'commit', 'import', 'rest after')     # as run.py takes them
STORED = ('start', 'edit', 'break', 'repair', 'lint', 'import')                                 # no version can do these without a write
FIELDS = ('seconds', 'settled', 'told', 'missing', 'wrong', 'daemon_wrote', 'steal', 'rows', 'log_bytes', 'unseen', 'cpu', 'starts', 'children', 'longest_lock')


def commands(step):
    return collections.Counter(step['starts'].get('child', {}))


def processor(step):
    return step['cpu'].get('daemon', 0) + step['cpu'].get('child', 0)


def damage(r):
    """Why a result cannot be judged, or an empty list. A run that measured nothing must not look like a cheap one."""
    if r.get('error'):
        return [r['error'].strip().splitlines()[-1]]
    names = [s.get('name') for s in r.get('steps', [])]
    if names != list(STEPS):
        return [f"steps {names} instead of {list(STEPS)}"]
    return [f"{s['name']}: {x}" for s in r['steps'] for x in idle(s)]


def idle(s):
    """What a step lacks that every version has in it."""
    if s.get('skipped'):
        return ['did not run']
    lost = [k for k in FIELDS if k not in s]
    if lost:
        return [f"no {', '.join(lost)}"]
    name, stored = s['name'], s['rows'] and s['log_bytes'] and s['daemon_wrote']
    checks = {
        f"{s['unseen']} parts of a log were not read": s['unseen'],
        'nothing was written to the stores': name in STORED and not stored,
        'the linter never started': name in ('start', 'lint') and not commands(s)[LINTER],
        'no daemon was seen': name == 'start' and not s['cpu'].get('daemon'),
        'no test ran on the other machine': name in ('start', 'edit', 'break') and not s['cpu'].get('remote'),
        'nobody listened for the message': name in ('break', 'repair') and not (s['told'] or s['missing'])}
    return [what for what, wrong in checks.items() if wrong]


def sound(results, runs):
    """The results that can be judged, and what is wrong with the others or missing."""
    good, why = {x: [] for x in LABELS}, []
    for label in LABELS:
        had = sorted(r.get('run') for r in results[label])
        if had != list(range(1, runs + 1)):
            why.append(f'{label}: results of the runs {had}, not of 1 to {runs}')
        for r in results[label]:
            bad = damage(r) or [f"{s['name']}: stable did not come to rest" for s in r['steps'] if label == 'stable' and not s['settled']]
            why += [f'{label}: {x}' for x in bad]
            if not bad:
                good[label].append(r)
    return good, why


def faults(results):
    """step -> reasons. Each run of the candidate is judged against stable's run of the same number: one that is over is enough."""
    red = collections.defaultdict(list)
    stable = {r['run']: r for r in results['stable']}
    for r in results['candidate']:
        if r['run'] in stable:
            for old, new in zip(stable[r['run']]['steps'], r['steps']):
                red[new['name']] += compare(old, new)
    for name in STEPS:
        used = [[processor(s) for r in results[x] for s in r['steps'] if s['name'] == name] for x in ('stable', 'candidate')]
        if min(map(len, used)) >= CPU_RUNS and min(used[1]) > max(CPU_FLOOR, RATIO * max(used[0])):
            red[name].append(f'{min(used[1]):.1f} to {max(used[1]):.1f} processor seconds, stable at most {max(used[0]):.1f}')
    return {k: list(dict.fromkeys(v)) for k, v in red.items() if v}


def compare(old, new):
    """Why one step of the candidate is over stable's same step."""
    out, saves = [], (old.get('saves', 0), new.get('saves', 0))
    # The agent saves files until the linter is done, so a slow machine gets more of them than stable's.
    more = max(1, saves[1] / saves[0]) if all(saves) else 1
    def over(what, noise, a, b, more=more):
        if b - noise > RATIO * a * more:
            out.append(f'{b} {what}, stable {a}' + (f' with {saves[0]} instead of {saves[1]} saved files' if more > 1 else ''))
    over('rows', 0, old['rows'], new['rows'])
    over('child processes', LOOKS, old['children'], new['children'])
    for command, n in sorted(commands(new).items()):
        if was := commands(old)[command]:       # one that stable never starts counts in the sum only
            over(f'starts of `{command}`', LOOK[command], was, n, 1 if command == LINTER else more)
    out += [f'never told: {x}' for x in new['missing']] + [f'wrongly told: {x}' for x in new['wrong'][:3]]
    if old['settled'] and not new['settled']:
        out.append(f"not done after {new['seconds']:.0f} s, stable after {old['seconds']:.0f} s")
    return out


def table(results):
    cpu = lambda s, k: f"{s['cpu'].get(k, 0):.1f}"
    lines = ['| Step | Version | Seconds | CPU s: daemon | children | other machine | Rows | Log MB | Written MB | Children | Longest lock ms | Told after s | Steal % |', '|' + '---|' * 13]
    for name in dict.fromkeys(s['name'] for x in results.values() for r in x for s in r['steps']):
        for label in LABELS:
            for r in results[label]:
                for s in r['steps']:
                    if s['name'] == name and not s.get('skipped'):
                        told = ', '.join(map(str, s['told'].values())) or ('**never**' if s['missing'] else '')
                        lines.append(f"| {name} | {label} {r['version'].split()[-1]} | {s['seconds']}{'' if s['settled'] else ' (not settled)'} | {cpu(s, 'daemon')} | {cpu(s, 'child')} | {cpu(s, 'remote')} "
                                     f"| {s['rows']} | {s['log_bytes'] / 1e6:.1f} | {s['daemon_wrote'] / 1e6:.1f} | {s['children']} | {s['longest_lock'][0]} | {told} | {s['steal']} |")
    lines += ['', 'Child processes by command:', '']
    for name in dict.fromkeys(s['name'] for x in results.values() for r in x for s in r['steps']):
        for label in LABELS:
            for r in results[label][:1]:
                for s in r['steps']:
                    if s['name'] == name and s.get('children'):
                        lines.append(f"- {name}, {label}: " + ', '.join(f'{c} {n}' for c, n in commands(s).most_common(6)))
    return '\n'.join(lines)


def verdict(results, runs=1):
    """Red needs one good pair of the candidate and stable, green needs all runs of all versions."""
    good, why = sound(results, runs)
    red = faults(good)
    if red:
        return 'RED', [f'{k}: {x}' for k, v in red.items() for x in v] + [f'INCOMPLETE {x}' for x in why], red
    return ('NO VERDICT' if why else 'GREEN'), why, {}


def load(folder):
    results = {x: [] for x in LABELS}
    for f in sorted(Path(folder).rglob('*.json')):
        r = json.loads(f.read_text())
        number = re.search(r'-(\d+)$', f.parent.name)      # result-<version>-<run>
        results[r['label']].append(dict(r, run=int(number[1]) if number else 1))
    return results


def main(argv):
    a = argparse.ArgumentParser()
    a.add_argument('folder')
    a.add_argument('--expect', default='')
    a.add_argument('--runs', type=int, default=1, help='results that each version must have')
    opt = a.parse_args(argv)
    try:
        got = load(opt.folder)
        word, why, red = verdict(got, opt.runs)
        text = table(sound(got, opt.runs)[0])
    except Exception as e:                      # Python's own exit code for this would say red
        print(f'## Load check: NO VERDICT\n\n- the results cannot be read: {type(e).__name__}: {e}')
        return 2
    print(f'## Load check: {word}\n', *[f'- {x}' for x in why], '', text, sep='\n')
    if word == 'NO VERDICT':
        return 2
    if opt.expect:
        want = set(opt.expect.split(','))
        print(f'\nExpected red: {sorted(want)}, red: {sorted(red)}')
        return 2 if any(x.startswith('INCOMPLETE') for x in why) else int(set(red) != want)
    return int(word == 'RED')


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
