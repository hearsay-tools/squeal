"""The verdict: judge.py <folder with result files> [--expect <step>,<step>]

Compares the candidate with stable, step by step, and prints the beta before it beside them. A result file is what
run.py writes, with the label `candidate`, `previous` or `stable`; there may be several of each.
Exit 0 green, 1 red, 2 no verdict: a run is missing, damaged or measured nothing. A fault that the good runs show stays red.
With --expect, 0 when exactly these steps are red: the proof that the check works."""
import argparse, collections, json, statistics, sys
from pathlib import Path

RATIO = 3             # Counts repeat within a few percent between runs. The faults people met were 5 to 100 times stable.
ROWS_FLOOR = 2000     # Fewer rows in a step are one small transaction: a few milliseconds, whatever stable needs.
STARTS_FLOOR = 60     # The betas start 60 in a minute of rest (stable 21), and those took 0.1 processor seconds.
CPU_RUNS = 3          # Processor time varies with the runner's machine. It is judged only when this many runs of each agree.
CPU_FLOOR = 5         # seconds in a step
LINTER = 'node oxlint' # Its starts depend on the files to lint, not on how often the agent saves meanwhile.
LABELS = ('stable', 'previous', 'candidate')
STEPS = ('start', 'rest', 'edit', 'break', 'repair', 'lint', 'commit', 'import', 'rest after')     # as run.py takes them
STORED = ('start', 'edit', 'break', 'repair', 'lint', 'import')                                 # no version can do these without a write
FIELDS = ('seconds', 'settled', 'told', 'missing', 'wrong', 'daemon_wrote', 'steal', 'rows', 'log_bytes', 'unseen', 'cpu', 'starts', 'children', 'longest_lock')


def middle(results, name, read):
    values = [read(s) for r in results for s in r['steps'] if s['name'] == name and not s.get('skipped')]
    return statistics.median_low(values) if values else 0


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
    out = []
    for s in r['steps']:
        lost = [k for k in FIELDS if k not in s]
        if s.get('skipped') or lost:
            out.append(f"{s['name']}: did not run" if s.get('skipped') else f"{s['name']}: no {', '.join(lost)}")
            continue
        if s['unseen']:
            out.append(f"{s['name']}: {s['unseen']} parts of a log were not read")
        if s['name'] in STORED and not (s['rows'] and s['log_bytes'] and s['daemon_wrote']):
            out.append(f"{s['name']}: nothing was written to the stores")
        if s['name'] in ('start', 'lint') and not commands(s)[LINTER]:
            out.append(f"{s['name']}: the linter never started")
        if s['name'] == 'start' and not s['cpu'].get('daemon'):
            out.append('start: no daemon was seen')
        if s['name'] in ('start', 'edit', 'break') and not s['cpu'].get('remote'):
            out.append(f"{s['name']}: no test ran on the other machine")
        if s['name'] in ('break', 'repair') and not (s['told'] or s['missing']):
            out.append(f"{s['name']}: nobody listened for the message")
    return out


def sound(results, runs):
    """The results that can be judged, and what is wrong with the others or missing."""
    good, why = {x: [] for x in LABELS}, []
    for label in LABELS:
        if len(results[label]) != runs:
            why.append(f'{label}: {len(results[label])} results, not {runs}')
        for r in results[label]:
            bad = damage(r)
            why += [f'{label}: {x}' for x in bad]
            if not bad:
                good[label].append(r)
    return good, why


def faults(results):
    """step -> reasons."""
    red = collections.defaultdict(list)
    stable, mine = results['stable'], results['candidate']
    for name in dict.fromkeys(s['name'] for r in mine for s in r['steps']):
        steps = [s for r in mine for s in r['steps'] if s['name'] == name]
        # The agent saves files until the linter is done, so a slow machine gets more of them than stable's.
        saves = [middle(x, name, lambda s: s.get('saves', 0)) for x in (stable, mine)]
        more = max(1, saves[1] / saves[0]) if all(saves) else 1
        def over(what, floor, read, more=more):
            a, b = middle(stable, name, read), middle(mine, name, read)
            if b > floor and b > RATIO * a * more:
                red[name].append(f'{b} {what}, stable {a}' + (f' with {saves[0]} instead of {saves[1]} saved files' if more > 1 else ''))
        over('rows', ROWS_FLOOR, lambda s: s['rows'])
        over('child processes', STARTS_FLOOR, lambda s: s['children'])
        for command in sorted({c for s in steps for c in commands(s)}):
            if middle(stable, name, lambda s: commands(s)[command]):   # one that stable never starts counts in the sum only
                over(f'starts of `{command}`', STARTS_FLOOR, lambda s: commands(s)[command], 1 if command == LINTER else more)
        for s in steps:
            red[name] += [f'never told: {x}' for x in s['missing']] + [f'wrongly told: {x}' for x in s['wrong'][:3]]
        rests = [[s['settled'] for r in x for s in r['steps'] if s['name'] == name] for x in (stable, mine)]
        if all(rests[0]) and not any(rests[1]):
            red[name].append(f"not done after {steps[0]['seconds']:.0f} s, stable after {middle(stable, name, lambda s: s['seconds']):.0f} s")
        used = [[processor(s) for r in x for s in r['steps'] if s['name'] == name] for x in (stable, mine)]
        if min(map(len, used)) >= CPU_RUNS and min(used[1]) > max(CPU_FLOOR, RATIO * max(used[0])):
            red[name].append(f'{min(used[1]):.1f} to {max(used[1]):.1f} processor seconds, stable at most {max(used[0]):.1f}')
    return {k: list(dict.fromkeys(v)) for k, v in red.items() if v}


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
    """Red needs one good run of the candidate and of stable, green needs all runs of all versions."""
    good, why = sound(results, runs)
    red = faults(good) if good['stable'] and good['candidate'] else {}
    if red:
        return 'RED', [f'{k}: {x}' for k, v in red.items() for x in v] + [f'INCOMPLETE {x}' for x in why], red
    return ('NO VERDICT' if why else 'GREEN'), why, {}


def load(folder):
    results = {x: [] for x in LABELS}
    for f in sorted(Path(folder).rglob('*.json')):
        r = json.loads(f.read_text())
        results[r['label']].append(r)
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
