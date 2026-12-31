"""PROBE ONLY (032-1263): what a push in another worktree does to saved passes of tests that look at .git/config.
stable.py <label> <package folder> <new work folder>"""
import json, sys
from pathlib import Path
from gap import World, now, sleep

label, package, work = sys.argv[1], *(Path(x).resolve() for x in sys.argv[2:4])
w = World(package, work)
LOOK = {
    'read': "fs.statSync('.git');try{fs.readFileSync('.git/config')}catch{}",
    'stat': "fs.statSync('.git');fs.statSync('.git/config',{throwIfNoEntry:false})",
    'common': "const g=fs.statSync('.git').isFile()?/gitdir: (.*)/.exec(fs.readFileSync('.git','utf8'))[1].replace(/worktrees.*/,''):'.git/';fs.readFileSync(g+'config')",
}
for name, body in LOOK.items():
    (w.tree / f'test/{name}.test.mjs').write_text(f"import {{ it }} from 'vitest';\nimport fs from 'node:fs';\nit('{name}', () => {{ {body} }});\n")
w.git('add', '.'); w.git('commit', '-qm', 'looks')
w.git('init', '-q', '--bare', work / 'origin.git'); w.git('remote', 'add', 'origin', work / 'origin.git')
w.git('worktree', 'add', '-q', '-b', 'linked', w.peer); w.git('worktree', 'add', '-q', '-b', 'pushes', work / 'w3')
(w.peer / 'node_modules').symlink_to(w.tree / 'node_modules')
names = [f'test/{n}.test.mjs' for n in LOOK]


def told(tree):
    code, out, err = w.sq('status', '--json', *names, cwd=tree)
    try:
        files = json.loads(out)['selection']['testFiles']
    except Exception:
        return out[-400:] + err[-400:]
    return {f['path'][5:-9]: ' '.join(str(f.get(k)) for k in ('state', 'verdict', 'reason') if f.get(k)) for f in files}


def look(what, tree):
    end = now() + 12        # what is stale at any time, and what stands at the end
    seen, last = [], None
    while now() < end:
        got = told(tree)
        if got != last:
            seen.append(got); last = got
        sleep(.4)
    print(json.dumps(dict(version=label, tree=tree.name, step=what, seen=seen)), flush=True)


for tree in (w.tree, w.peer):
    print(label, 'start', tree.name, w.sq('start', cwd=tree)[0])
    code, out, err = w.sq('status', '--wait=60000', *names, cwd=tree)
    print(label, tree.name, 'wait', code, out[-700:])
    look('before', tree)
    for what in (('push', '-q', '-u', 'origin', 'pushes'), ('branch', '-q', '--track', 'late', 'origin/pushes'), ('branch', '-q', '-D', 'late')):
        if what[0] == 'push' and tree == w.peer:
            what = ('config', 'probe.x', 'y')
        w.git(*what, cwd=work / 'w3')
        w.hook('stop', 'claude-code', 'stop', cwd=tree)
        look(' '.join(what[:3]), tree)
    w.sq('stop', cwd=tree)
