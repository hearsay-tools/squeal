#!/usr/bin/env python3
"""Recount raw rows from downloaded artifacts or artifact ZIPs without extraction.

This does not run Squeal or any tests. Unknown and crossed samples remain
separate from comparisons. Summaries are retained as a second accounting path.
"""
import argparse
from collections import Counter, defaultdict
import io
import json
from pathlib import Path
import zipfile


def streams(path):
    if path.suffix == '.zip':
        with zipfile.ZipFile(path) as archive:
            for name in archive.namelist():
                if name.endswith(('observations.jsonl', 'summary.json')):
                    with archive.open(name) as raw:
                        yield name, io.TextIOWrapper(raw)
    else:
        for file in sorted(path.rglob('*')):
            if file.name in ['observations.jsonl', 'summary.json']:
                with file.open() as raw:
                    yield str(file.relative_to(path)), raw


def recount(rows):
    oracles = defaultdict(dict)
    metrics = Counter()
    details = dict(wrong=[], countMismatches=[], failureBeforeOwn=[],
                   calibration=[], settled=[], rest=[], crashes=[], idle=[])
    hook_names = Counter()
    for row in rows:
        kind = row['kind']
        if kind == 'oracle':
            oracles[row['root']][row['tree']] = row['truth']
        elif kind == 'snapshot':
            metrics['samples'] += 1
            if row['crossed']:
                metrics['crossed'] += 1
                continue
            truth = oracles[row['root']].get(row['tree'])
            if truth is None:
                metrics['unverified'] += 1
                continue
            metrics['verified'] += 1
            metrics['currentFileSamples'] += len(row['current'])
            for path, got in row['current'].items():
                if truth.get(path) != got:
                    metrics['wrongCurrent'] += 1
                    details['wrong'].append(dict(root=row['root'], path=path,
                        got=got, expected=truth.get(path), t=row['t']))
        elif kind == 'unreadable-status':
            metrics['unreadable'] += 1
        elif kind == 'hook':
            metrics['hooks'] += 1
            metrics['hooksWithCounts'] += row['stated'] is not None
            metrics['hooksWithStableCounts'] += len(row['actual']) == 2 and row['actual'][0] == row['actual'][1]
            if row['countMismatch']:
                details['countMismatches'].append(row)
            if row.get('failureAbsentAfter'):
                details['failureBeforeOwn'].append(row)
            metrics['failureDuringCall'] += bool(row.get('failureDuringCall'))
            for verdict, name in row['told']:
                hook_names[f"{row['root']}:{verdict}:{name}"] += 1
        elif kind == 'key-calibration':
            details['calibration'].append(dict(variant=row['variant'],
                differences=len(row['differences']), writerKeyed=row['writerKeyed'], readerKeyed=row['readerKeyed']))
        elif kind == 'settled':
            details['settled'].append(dict(phase=row['phase'], ms=row['ms'], allCurrent=row['allCurrent'],
                states={root:dict(Counter(r['state'] for r in state or [])) for root,state in row['rows'].items()}))
        elif kind in ['rest-witness', 'one-hook-after-rest']:
            record = {k:v for k,v in row.items() if k not in ['before','after']}
            if kind == 'one-hook-after-rest':
                record['beforeCount'] = len(row['before'])
                record['origins'] = dict(Counter(r['origin_kind']+':'+r['origin_worktree'] for r in row['after']))
            details['rest'].append(record)
        elif kind in ['crash-window', 'crash-window-final']:
            details['crashes'].append({k:v for k,v in row.items() if k not in ['rows','keys']})
        elif kind == 'idle-without-calls':
            details['idle'].append(row)
        elif kind == 'driver-error':
            details['driverError'] = row['error']
        elif kind == 'round-result':
            summary = row['summary']
            details['round'] = summary['round']
            details['version'] = summary['version']
            details['case'] = summary['case']
            details['variant'] = summary['variant']
            details['completed'] = summary['completed']
            details['final'] = {root:{k:v for k,v in state.items() if k not in ['truth','current','tree']}
                                for root,state in summary['final'].items()}
            details['requests'] = summary['requests']
            details['episodes'] = summary['episodes']
            details['summarySampleCounts'] = summary.get('sampleCounts')
            details['summaryWrongCount'] = len(summary['wrongCurrent'])
    details['metrics'] = dict(metrics)
    details['notifications'] = dict(hook_names)
    return details


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('paths', nargs='+', type=Path)
    parser.add_argument('--out', required=True, type=Path)
    options = parser.parse_args()
    results = []
    for path in options.paths:
        for name, stream in streams(path):
            if not name.endswith('observations.jsonl'):
                continue
            record = recount(json.loads(line) for line in stream)
            record['artifact'] = path.name
            record['member'] = name
            results.append(record)
    options.out.write_text(json.dumps(results, indent=2)+'\n')
    for version in ['base','head']:
        counted = [r for r in results if r.get('version') == version and r.get('completed')]
        totals = Counter()
        for result in counted:
            totals.update(result['metrics'])
        print(json.dumps(dict(version=version, rounds=len(counted),
            variants=dict(Counter(r['variant'] for r in counted)), metrics=dict(totals))))
    print(json.dumps(dict(driverErrors=sum('driverError' in r for r in results))))


if __name__ == '__main__':
    main()
