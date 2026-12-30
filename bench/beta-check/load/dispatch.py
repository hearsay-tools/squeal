"""Starts the load check on GitHub for a commit and brings its verdict back: dispatch.py <commit or beta tag> [new folder]

Exit 0 green, 1 red, 2 no verdict (GitHub, a runner or the check itself failed). Prints the verdict."""
import json, subprocess as sp, sys, tempfile, time
from datetime import datetime, timedelta, timezone
from pathlib import Path

WORKFLOW, REPO = 'load-check.yml', 'hearsay-tools/squeal'
LIMIT = 75 * 60        # packages at most 30 minutes, a version 16, the verdict 5, and a wait for free runners


def gh(*args):
    """A lost answer is asked for again."""
    for attempt in range(5):
        p = sp.run(['gh', *map(str, args), '-R', REPO], capture_output=True, text=True)
        if not p.returncode:
            return p.stdout
        time.sleep(5 * attempt)
    raise RuntimeError(f'gh {args[0]} {args[1]}: {p.stderr.strip()[-400:]}')


def start(commit):
    since = (datetime.now(timezone.utc) - timedelta(seconds=30)).strftime('%Y-%m-%dT%H:%M:%SZ')
    known = {r['databaseId'] for r in json.loads(gh('run', 'list', '--workflow', WORKFLOW, '--limit', 50, '--json', 'databaseId'))}
    p = sp.run(['gh', 'workflow', 'run', WORKFLOW, '-R', REPO, '--ref', 'main', '-f', f'commit={commit}'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError('not started: ' + p.stderr.strip()[-400:])
    for _ in range(24):
        time.sleep(5)
        for r in json.loads(gh('run', 'list', '--workflow', WORKFLOW, '--created', f'>={since}', '--json', 'databaseId,displayTitle')):
            if r['databaseId'] not in known and r['displayTitle'] == f'Load check {commit}':
                return r['databaseId']
    raise RuntimeError('GitHub did not name the started run')


def finish(run, out):
    end = time.monotonic() + LIMIT
    while time.monotonic() < end:
        ended = json.loads(gh('run', 'view', run, '--json', 'status,conclusion'))
        if ended['status'] == 'completed':
            break
        time.sleep(60)
    else:
        raise RuntimeError(f'run {run} did not end within {LIMIT // 60} minutes')
    gh('run', 'download', run, '-n', 'verdict', '-D', out)
    text = (Path(out) / 'verdict.md').read_text()
    word = text.partition('\n')[0].removeprefix('## Load check: ')
    if word == 'GREEN' and ended['conclusion'] != 'success':
        return 2, f"NO VERDICT: green, but the workflow ended with {ended['conclusion']}\n\n{text}"
    return {'GREEN': 0, 'RED': 1}.get(word, 2), text


if __name__ == '__main__':
    try:
        run = start(sys.argv[1])
        print(f'https://github.com/{REPO}/actions/runs/{run}', flush=True)
        code, text = finish(run, sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp())
    except (RuntimeError, OSError) as e:
        print('NO VERDICT:', e)
        sys.exit(2)
    print(text)
    sys.exit(code)
