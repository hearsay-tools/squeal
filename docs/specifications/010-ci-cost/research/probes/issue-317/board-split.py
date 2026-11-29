#!/usr/bin/env python3
"""Split docs/board.md into the index and per-state files of row 010-40 (#317).

Python 3 standard library only, deterministic. Run from the repository root:

    python3 docs/specifications/010-ci-cost/research/probes/issue-317/board-split.py

It reads the monolithic docs/board.md, replaces docs/board/ with fresh output,
moves docs/specifications/001-core-loop/board-archive.md to
docs/board/archived/001-core-loop.md when it is still at the old path, rewrites
docs/board.md as the index, and checks that every task-table row of the old
board appears in exactly one new file, byte-identical except for one rewrite:
a relative Markdown link `](specifications/` becomes `](../../specifications/`,
since the row now sits two directories deeper. It writes the counts to
board-split-result.json beside this script, prints them, and exits non-zero
when a row is lost, duplicated or changed, or a prose line is in no new file.
"""
import collections
import json
import os
import re
import shutil
import sys

ROOT = os.getcwd()
BOARD = os.path.join(ROOT, 'docs', 'board.md')
OUT = os.path.join(ROOT, 'docs', 'board')
SPECS = os.path.join(ROOT, 'docs', 'specifications')
OLD_001 = os.path.join(SPECS, '001-core-loop', 'board-archive.md')
NEW_001 = os.path.join(OUT, 'archived', '001-core-loop.md')
RESULT = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'board-split-result.json')
# Old prose lines the index rewrites on purpose: the intro names the new files,
# and the Feature 001 section becomes the index's line for its archive.
REWRITTEN_PROSE = ('Current and planned tasks. ', '## Feature 001: core validation loop (archived)',
                   'Spec: `specifications/001-core-loop/spec.md`, frozen 2026-10-17 as history;')

# Rows the status rule leaves active that are finished on reading. Each moves a
# row to its archive only; the reverse direction would fail scripts/check-board.ts.
FINISHED_BY_HAND = {
    '015-108': 'landed on main as 0.1.415 and released in 0.1.416',
    '015-109': 'landed on main as 0.1.415 and released in 0.1.416',
    '015-25': 'research findings in, carried on by code row 015-29',
    '015-30': 'research findings in, spec D9 amended, carried on by 015-12',
    '015-58': 'research findings in, the recommendation handed on',
    '015-10': 'all three parts (A, B, C) done',
    '011-266': 'S2 decided by row 011-273 option B, S3 settled by 011-268 and 011-269',
    '021-20': 'part one released in 0.1.448, part two in 0.1.450',
    'gh-187': 'closed as covered by 0.1.432 and 0.1.433; its remaining part moved to row 020-19',
    'gh-95': 'approved and numbered as row 003-50 ("to 003-50"), which is open in 003',
}

FINISHED_START = re.compile(r'(done|dropped|released|superseded|closed)\b')
MOVED = re.compile(r'\b(moved (to|into) rows?|taken as rows?|merged into|approved as rows?'
                   r'|approved for (research|build) \(rows?)\b')
PART = re.compile(r'\bpart\b')
SEPARATOR = re.compile(r'\|(\s*:?-+:?\s*\|)+\s*$')
RELEASE_PARAGRAPH = re.compile(
    r'\*\*(Released|Release complete|Version note|Version claim|Candidate version claim)')
LINK_FROM_DOCS = '](specifications/'
LINK_FROM_BOARD = '](../../specifications/'


def cells(line):
    return [c.strip() for c in re.split(r'(?<!\\)\|', line.strip())[1:-1]]


def status_head(status):
    """The status cell without leading formatting, lower case, before `was:`."""
    s = status.lstrip('`* ').lower()
    return s, s.split('was:')[0]


def is_finished(status):
    """The rule of scripts/check-board.ts; keep the two in step."""
    s, head = status_head(status)
    if 'open until' in head:
        return False
    if FINISHED_START.match(s):
        return True
    return bool(MOVED.search(head)) and not PART.search(head)


def row_key(line):
    return cells(line)[0].split()[0].rstrip(':')


def spec_slug(heading):
    m = re.match(r'## Feature (\d{3}):', heading)
    if not m:
        return None
    found = [d for d in sorted(os.listdir(SPECS)) if d.startswith(m.group(1) + '-')]
    if len(found) != 1:
        sys.exit(f'no single spec directory for {heading!r}: {found}')
    return found[0]


def parse(lines):
    """Sections of the board: heading, kind, slug, then subsections of units.

    A unit is ('para', lines) or ('table', header lines, row lines). A table
    without its own header uses the last header of its section.
    """
    sections = []
    section = {'heading': None, 'kind': 'preamble', 'slug': None, 'subs': []}
    sub = {'heading': None, 'units': []}
    section['subs'].append(sub)
    sections.append(section)
    header = None
    block = []

    def flush():
        nonlocal block, header
        if not block:
            return
        if block[0].startswith('|'):
            if not all(line.startswith('|') for line in block):
                sys.exit(f'mixed table and prose block: {block[0][:80]!r}')
            if len(block) > 1 and 'Status' in cells(block[0]) and SEPARATOR.match(block[1]):
                header = block[:2]
                rows = block[2:]
            else:
                rows = block
            if header is None:
                sys.exit(f'table rows without a header: {block[0][:80]!r}')
            if any(SEPARATOR.match(r) or 'Status' in cells(r) for r in rows):
                sys.exit(f'second header inside a table: {block[0][:80]!r}')
            sub['units'].append(('table', list(header), rows))
        else:
            sub['units'].append(('para', block))
        block = []

    for line in lines:
        if line.startswith('## ') or line.startswith('### '):
            flush()
            if line.startswith('## '):
                name = line[3:]
                kind = ('repository' if name == 'Repository coordination'
                        else 'standing' if name == 'Standing models'
                        else 'triage' if name == 'Triage'
                        else 'later' if name == 'Later'
                        else 'archived-001' if name.startswith('Feature 001:')
                        else 'spec')
                section = {'heading': line, 'kind': kind,
                           'slug': spec_slug(line) if kind == 'spec' else None, 'subs': []}
                sections.append(section)
                header = None
            sub = {'heading': line if line.startswith('### ') else None, 'units': []}
            section['subs'].append(sub)
        elif line == '':
            flush()
        else:
            if line.startswith('|') and block and not block[-1].startswith('|'):
                flush()  # a table row glued to the paragraph above it (old board line 479, gh-258)
            block.append(line)
    flush()
    return sections


class Files:
    """Output files in first-touch order, each a list of chunks."""

    def __init__(self):
        self.files = collections.OrderedDict()
        self.headed = set()

    def add(self, path, title, section, sub, chunk):
        if path not in self.files:
            self.files[path] = [title]
        if section['heading'] and (path, section['heading']) not in self.headed:
            self.headed.add((path, section['heading']))
            self.files[path].append(section['heading'])
        if sub['heading'] and (path, id(sub)) not in self.headed:
            self.headed.add((path, id(sub)))
            self.files[path].append(sub['heading'])
        self.files[path].append(chunk)


def board_link(text):
    return text.replace(LINK_FROM_DOCS, LINK_FROM_BOARD)


def route_row(section, row, overrides_used):
    status = cells(row)[1]
    finished = is_finished(status)
    key = row_key(row)
    if not finished and key in FINISHED_BY_HAND:
        finished = True
        overrides_used[key] += 1
    kind = section['kind']
    if kind == 'triage':
        s, _ = status_head(status)
        if finished:
            return 'archived/triage.md'
        if s.startswith('proposed'):
            return f'proposed/{key}.md'
        if s.startswith('approved'):
            return f'approved/{key}.md'
        return 'active/triage.md'
    name = 'repository' if kind == 'repository' else section['slug']
    return f"{'archived' if finished else 'active'}/{name}.md"


def title_for(path, section):
    state, name = path.split('/')
    if state in ('proposed', 'approved'):
        return None
    what = {'repository': 'Repository coordination', 'triage': 'Triage',
            'releases': 'Releases'}.get(name[:-3], section['heading'][3:] if section['heading'] else name)
    if state == 'active':
        return f'# Open rows: {what}\n\nThe coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/{name}`.'
    return f'# Finished rows: {what}\n\nMoved verbatim from `docs/board.md`; history only. The coordinator appends finished rows here (`docs/board.md`, Layout).'


def split(sections):
    files = Files()
    overrides_used = collections.Counter()
    index_paragraphs = []
    standing = None
    for section in sections:
        kind = section['kind']
        if kind == 'standing':
            standing = section
            continue
        if kind == 'archived-001':
            continue  # described by the index's archive list; the rows are in 001-core-loop.md
        routed_subs = []
        for sub in section['subs']:
            routed = []
            for unit in sub['units']:
                if unit[0] == 'table':
                    by_path = collections.OrderedDict()
                    for row in unit[2]:
                        by_path.setdefault(route_row(section, row, overrides_used), []).append(row)
                    routed.append(('table', unit[1], by_path))
                else:
                    routed.append(unit)
            routed_subs.append((sub, routed))
        any_active = any(p.startswith('active/') for _, routed in routed_subs
                         for u in routed if u[0] == 'table' for p in u[2])
        own = ('repository' if kind in ('repository', 'later') else
               'triage' if kind == 'triage' else section['slug'])
        for sub, routed in routed_subs:
            paths = [p for u in routed if u[0] == 'table' for p in u[2]]
            if kind == 'preamble':
                prose = None
            elif kind == 'triage':
                prose = 'archived/triage.md'
            elif kind == 'later':
                prose = 'active/repository.md'
            elif any(p.startswith('active/') for p in paths) or (not paths and any_active):
                prose = f'active/{own}.md'
            else:
                prose = f'archived/{own}.md'
            for unit in routed:
                if unit[0] == 'para':
                    text = unit[1]
                    if kind == 'preamble':
                        if text[0].startswith(('# Board', 'Current and planned tasks', 'Status values:')):
                            index_paragraphs.append(text)
                        else:
                            files.add('archived/releases.md', title_for('archived/releases.md', section),
                                      {'heading': None}, {'heading': None}, board_link('\n'.join(text)))
                        continue
                    target = prose
                    if RELEASE_PARAGRAPH.match(text[0]):
                        target = ('archived/releases.md' if kind == 'repository'
                                  else f'archived/{own}.md')
                    sec = {'heading': None} if target == 'archived/releases.md' else section
                    files.add(target, title_for(target, section), sec, sub, board_link('\n'.join(text)))
                else:
                    _, header, by_path = unit
                    for path, rows in by_path.items():
                        title = title_for(path, section)
                        if title is None:
                            if path in files.files:
                                sys.exit(f'two triage rows for {path}')
                            files.files[path] = ['# ' + cells(rows[0])[0]]
                            files.files[path].append('\n'.join(header + [board_link(r) for r in rows]))
                            continue
                        files.add(path, title, section, sub, '\n'.join(header + [board_link(r) for r in rows]))
    missing = set(FINISHED_BY_HAND) - set(overrides_used)
    extra = {k: n for k, n in overrides_used.items() if n != 1}
    if missing or extra:
        sys.exit(f'hand classification matched no row or several: {sorted(missing)} {extra}')
    return files, index_paragraphs, standing


def index(files, index_paragraphs, standing, archive_001_rows):
    active = sorted(p for p in files.files if p.startswith('active/'))
    archived = sorted(p for p in files.files if p.startswith('archived/')) + ['archived/001-core-loop.md']
    archived = sorted(set(archived))

    def label(path):
        first = files.files[path][0] if path in files.files else ''
        return first.split(': ', 1)[1].split('\n')[0] if ': ' in first.split('\n')[0] else path

    out = ['# Board']
    intro = index_paragraphs[1][0].replace(
        'The coordinator keeps this file; workers do not edit it.',
        'The coordinator keeps this file and the files under `docs/board/`; workers do not edit them.')
    out.append(intro)
    out.append('\n'.join(index_paragraphs[2]))
    out.append(LAYOUT)
    out.append('## Open rows\n\n' + '\n'.join(f'- [{label(p)}](board/{p})' for p in active)
               + '\n\nTriage rows awaiting the human are one file each under `docs/board/proposed/`; '
               'rows the human approved that wait for a number, under `docs/board/approved/`.')
    lines = []
    for p in archived:
        if p == 'archived/001-core-loop.md':
            lines.append(f'- [Feature 001: core validation loop](board/{p}): frozen 2026-10-17 as history, '
                         f'its {archive_001_rows} closed rows; its subsystems continue as Feature 011 (core), '
                         '012 (Claude Code adapter) and 013 (Vitest runner); the decisions behind the split are in '
                         '`specifications/001-core-loop/split-proposal.md`.')
        else:
            lines.append(f'- [{label(p)}](board/{p})')
    out.append('## Finished rows\n\n' + '\n'.join(lines))
    out.append(RECIPES)
    out.append('\n\n'.join([standing['heading']] + ['\n'.join(u[1]) for s in standing['subs'] for u in s['units']]))
    return '\n\n'.join(out) + '\n'


LAYOUT = '''## Layout

| Path | Holds |
| --- | --- |
| `docs/board.md` | This index: purpose, status values, the layout, one link per open-rows file, grep recipes, standing models. No task rows, no release notes. |
| `docs/board/active/<NNN-slug>.md` | One per spec with open rows (slug = the spec directory name), plus `repository.md` (Repository coordination and Later) and `triage.md` (open Triage rows that are neither proposed nor approved, such as held or in part done): open rows verbatim under their wave headings. |
| `docs/board/proposed/gh-<N>.md` | One Triage row awaiting the human's decision: a heading, then the one-row table. The file name is the row's key: `gh-<N>` for an issue; a few older rows keep other keys (`023-54`, `vitest-env-owner`). |
| `docs/board/approved/gh-<N>.md` | One Triage row the human approved that its coordinator has not yet numbered and moved into a spec. |
| `docs/board/archived/<NNN-slug>.md`, `repository.md`, `triage.md`, `releases.md` | Finished rows verbatim under their original wave headings; release notes; finished Triage rows. |

A row is finished when its status cell starts `done`, `dropped`, `released`, `superseded` or `closed` (and its current state, before any `was:`, does not say `open until`), or its current state says it moved to another row (`moved to row`, `moved into row`, `taken as row`, `merged into`, `approved as row`, `approved for research (row`) and not only in part. Anything else is open. `pnpm run check:board` (`scripts/check-board.ts`) enforces this layout; `docs/process.md` says when a row moves between the files.'''

RECIPES = '''## Finding rows

```sh
grep -l '| running' docs/board/active/*.md            # what is running
grep -n '| planned' docs/board/active/011-core.md     # a spec's planned rows
ls docs/board/proposed/ docs/board/approved/          # Triage awaiting the human, approved and not numbered
grep -rn '^| 011-321 ' docs/board/                     # one row by number, open or finished
grep -rln 'gh-217' docs/board/                         # every row naming an issue
```'''


def table_rows(text):
    """Task-table rows of a Markdown text: rows under a header with a Status cell."""
    rows, header = [], False
    for line in text.split('\n'):
        if line.startswith('## ') or line.startswith('### '):
            header = False
        if not line.startswith('|'):
            continue
        if 'Status' in cells(line):
            header = True
            continue
        if SEPARATOR.match(line) or not header:
            continue
        rows.append(line)
    return rows


def main():
    text = open(BOARD, encoding='utf-8').read()
    if not text.endswith('\n') or '\r' in text:
        sys.exit('docs/board.md must end with a newline and have no carriage returns')
    lines = text[:-1].split('\n')
    old_rows = table_rows(text)
    if len(old_rows) < 500:
        sys.exit(f'docs/board.md has {len(old_rows)} task rows; it looks split already')
    sections = parse(lines)
    files, index_paragraphs, standing = split(sections)

    if os.path.isdir(OUT):
        keep = os.path.exists(NEW_001) and not os.path.exists(OLD_001)
        saved = open(NEW_001, 'rb').read() if keep else None
        shutil.rmtree(OUT)
        if keep:
            os.makedirs(os.path.dirname(NEW_001))
            open(NEW_001, 'wb').write(saved)
    os.makedirs(os.path.join(OUT, 'archived'), exist_ok=True)
    if os.path.exists(OLD_001):
        os.replace(OLD_001, NEW_001)
    archive_001 = open(NEW_001, encoding='utf-8').read()
    archive_001_rows = len(table_rows(archive_001))

    written = {}
    for path, chunks in files.files.items():
        body = '\n\n'.join(chunks) + '\n'
        full = os.path.join(OUT, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, 'w', encoding='utf-8', newline='\n') as f:
            f.write(body)
        written[path] = body
    board = index(files, index_paragraphs, standing, archive_001_rows)
    with open(BOARD, 'w', encoding='utf-8', newline='\n') as f:
        f.write(board)

    # Row preservation: every old row in exactly one new file, byte-identical
    # after undoing the link rewrite; no new file holds a row the board did not.
    where = collections.defaultdict(list)
    relinked = 0
    for path, body in written.items():
        for row in table_rows(body):
            original = row.replace(LINK_FROM_BOARD, LINK_FROM_DOCS)
            relinked += original != row
            where[original].append(path)
    lost = [r[:100] for r in old_rows if r not in where]
    doubled = [r[:100] for r, ps in where.items() if len(ps) != 1]
    unknown = [r[:100] for r in where if r not in set(old_rows)]
    if table_rows(board):
        sys.exit('the index holds a task row')
    by_state = collections.Counter(p.split('/')[0] for ps in where.values() for p in ps)
    by_file = {p: len(table_rows(b)) for p, b in sorted(written.items())}
    old_prose = [l for l in lines if l and not l.startswith('|')]
    new_text = '\n'.join(list(written.values()) + [board]).replace(LINK_FROM_BOARD, LINK_FROM_DOCS)
    prose_missing = [l[:100] for l in old_prose if l not in new_text]
    result = {
        'old_board_bytes': len(text.encode('utf-8')),
        'old_task_rows': len(old_rows),
        'new_task_rows': sum(len(ps) for ps in where.values()),
        'rows_lost': lost, 'rows_in_several_files': doubled, 'rows_not_on_old_board': unknown,
        'rows_with_rewritten_links': relinked,
        'rows_by_state': dict(sorted(by_state.items())),
        'files_by_state': dict(sorted(collections.Counter(p.split('/')[0] for p in written).items())),
        'archive_001_rows_unchanged': archive_001_rows,
        'hand_classified': FINISHED_BY_HAND,
        'index_bytes': len(board.encode('utf-8')),
        'old_prose_lines': len(old_prose),
        'old_prose_lines_not_found_verbatim': prose_missing,
        'rows_by_file': by_file,
    }
    report = json.dumps(result, indent=2) + '\n'
    with open(RESULT, 'w', encoding='utf-8', newline='\n') as f:
        f.write(report)
    print(report, end='')
    if lost or doubled or unknown or len(old_rows) != result['new_task_rows']:
        sys.exit('row preservation failed')
    if [l for l in prose_missing if not l.startswith(REWRITTEN_PROSE)]:
        sys.exit('a prose line of the old board is in no new file')


if __name__ == '__main__':
    main()
