#!/usr/bin/env python3
"""Throwaway read-only board census. Requires Python 3 and Git; no dependencies."""
import collections
import datetime
import json
import os
import re
import subprocess
import sys

ref = sys.argv[1] if len(sys.argv) > 1 else 'origin/main'
sha = subprocess.check_output(['git', 'rev-parse', ref], text=True).strip()
load = os.getloadavg()
cpus = int(subprocess.check_output(['nproc'], text=True))
result = {'measured_at_utc': datetime.datetime.now(datetime.timezone.utc).isoformat(),
          'commit': sha, 'load_average': load, 'available_cpus_nproc': cpus,
          'logical_cpus_os': os.cpu_count()}
if load[0] > cpus:
    result['skipped'] = 'one-minute load exceeds available CPU count'
    print(json.dumps(result, indent=2))
    sys.exit(0)

def blob(path):
    return subprocess.check_output(['git', 'show', f'{sha}:{path}'])

result['package_version'] = json.loads(blob('package.json'))['version']
result['installed_cli_version'] = subprocess.check_output(
    [os.path.expanduser('~/.codex/plugins/data/squeal-hearsay/bin/squeal'), '--version'],
    text=True).strip()

def census(path):
    data = blob(path)
    counts = collections.Counter()
    row_bytes = collections.Counter()
    status_index = None
    unknown = []
    for number, line in enumerate(data.decode('utf-8').splitlines(keepends=True), 1):
        if not line.startswith('|'):
            continue
        cells = [cell.strip() for cell in re.split(r'(?<!\\)\|', line.strip())[1:-1]]
        if 'Status' in cells:
            status_index = cells.index('Status')
            continue
        if status_index is None or all(re.fullmatch(r':?-+:?', c) for c in cells):
            continue
        status = cells[status_index].lstrip('`* ').lower()
        initial = re.match(r'[a-z]+', status)
        initial = initial.group() if initial else '(empty)'
        counts[initial] += 1
        row_bytes[initial] += len(line.encode('utf-8'))
        if initial not in {'done', 'dropped', 'released', 'planned', 'running', 'review', 'proposed', 'approved'}:
            unknown.append({'line': number, 'key': cells[0][:100], 'status': cells[status_index][:180]})
    terminal = {'done', 'dropped', 'released'}
    total = sum(counts.values())
    terminal_count = sum(counts[key] for key in terminal)
    terminal_bytes = sum(row_bytes[key] for key in terminal)
    return {'utf8_bytes': len(data), 'newline_count': data.count(b'\n'),
            'logical_lines': len(data.splitlines()), 'status_table_rows': total,
            'initial_status_counts': dict(sorted(counts.items())),
            'initial_status_row_bytes': dict(sorted(row_bytes.items())),
            'terminal_rows': terminal_count, 'other_rows': total - terminal_count,
            'terminal_row_percent': round(terminal_count / total * 100, 2),
            'terminal_row_bytes': terminal_bytes,
            'terminal_bytes_percent_of_file': round(terminal_bytes / len(data) * 100, 2),
            'bytes_after_removing_terminal_lines_only': len(data) - terminal_bytes,
            'nonstandard_status_rows': len(unknown)}

result['board'] = census('docs/board.md')
result['existing_archive'] = census('docs/specifications/001-core-loop/board-archive.md')
print(json.dumps(result, indent=2))
