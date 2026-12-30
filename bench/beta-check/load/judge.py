"""The verdict: judge.py <folder with result files> [--expect <step>,<step>]

Compares the candidate with stable, step by step, and prints the beta before it beside them. A result file is what
run.py writes, with the label `candidate`, `previous` or `stable`; there may be several of each.
Exit 0 green, 1 red, 2 no verdict. With --expect, 0 when exactly these steps are red: the proof that the check works."""
import argparse, collections, json, statistics, sys
from pathlib import Path

RATIO = 3             # Counts repeat within a few percent between runs. The faults people met were 5 to 100 times stable.
ROWS_FLOOR = 2000     # Fewer rows in a step are one small transaction: a few milliseconds, whatever stable needs.
STARTS_FLOOR = 60     # The betas start 60 in a minute of rest (stable 21), and those took 0.1 processor seconds.
CPU_RUNS = 3          # Processor time varies with the runner's machine. It is judged only when this many runs of each agree.
CPU_FLOOR = 5         # seconds in a step
LINTER = 'node oxlint' # Its starts depend on the files to lint, not on how often the agent saves meanwhile.
LABELS = ('stable', 'previous', 'candidate')


def middle(results, name, read):
    values = [read(s) for r in results for s in r['steps'] if s['name'] == name and not s.get('skipped')]
    return statistics.median_low(values) if values else 0


def commands(step):
    return collections.Counter(step['starts'].get('child', {}))


def processor(step):
    return step['cpu'].get('daemon', 0) + step['cpu'].get('child', 0)


def broken(results):
    """Why there is no verdict, or an empty list."""
    out = [f'no result of {x}' for x in ('stable', 'candidate') if not results[x]]
    for label in ('stable', 'candidate'):
        for r in results[label]:
            if r['error']:
                out.append(f"{label}: {r['error'].strip().splitlines()[-1]}")
            out += [f"{label}: {s['name']} did not run" for s in r['steps'] if s.get('skipped')]
            out += [f"{label}: {s['name']}: {s['unseen']} parts of a log were not read" for s in r['steps'] if s.get('unseen')]
    return out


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


def verdict(results):
    why = broken(results)
    if why:
        return 'NO VERDICT', why, {}
    red = faults(results)
    return ('RED' if red else 'GREEN'), [f'{k}: {x}' for k, v in red.items() for x in v], red


def load(folder):
    results = {x: [] for x in LABELS}
    for f in sorted(Path(folder).rglob('*.json')):
        r = json.loads(f.read_text())
        results[r['label']].append(r)
    return results


if __name__ == '__main__':
    a = argparse.ArgumentParser()
    a.add_argument('folder')
    a.add_argument('--expect', default='')
    opt = a.parse_args()
    got = load(opt.folder)
    word, why, red = verdict(got)
    print(f'## Load check: {word}\n', *[f'- {x}' for x in why], '', table(got), sep='\n')
    if word == 'NO VERDICT':
        sys.exit(2)
    if opt.expect:
        want = set(opt.expect.split(','))
        print(f'\nExpected red: {sorted(want)}, red: {sorted(red)}')
        sys.exit(set(red) != want)
    sys.exit(word == 'RED')
