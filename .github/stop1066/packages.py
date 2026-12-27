#!/usr/bin/env python3
"""Row 032-1066 package identity probe.

Each mutation is observed by a real `squeal start` and Stop, then compared with
an independent node:test run.  The caller may set SQUEAL_LAUNCHER to a small
seccomp wrapper; its stderr is retained and must include the direct openat2
probe failure before any result is accepted.
"""
import hashlib, json, os, shutil, subprocess as sp, tempfile, time, uuid
from pathlib import Path

ROOT = Path(os.environ.get('GITHUB_WORKSPACE', '.')).resolve()
NODE = shutil.which('node') or 'node'
VERSIONS = os.environ.get('VERSIONS', 'base head stable').split()
ROUNDS = int(os.environ.get('ROUNDS', '2'))
KINDS = os.environ.get('KINDS', 'version link-folder link-folder-raised replace-folder link-outside').split()


def run(args, cwd, env, input=None, timeout=90):
    began = time.time_ns() // 1_000_000
    t = time.monotonic()
    p = sp.run(list(map(str, args)), cwd=cwd, env=env, input=input,
               text=True, capture_output=True, timeout=timeout)
    return {'args': list(map(str, args)), 'exit': p.returncode, 'out': p.stdout,
            'err': p.stderr, 'began': began, 'seconds': time.monotonic() - t}


def launcher(version):
    if version == 'stable':
        return [NODE, ROOT / 'published/stable/plugins/claude-code/dist/cli/squeal.mjs']
    return [ROOT / 'binaries' / version / 'squeal']


class PackageCase:
    def __init__(self, version, label):
        self.version, self.home = version, Path(tempfile.mkdtemp(prefix=f'pkg-{label}-'))
        self.session = f'pkg-{uuid.uuid4()}'
        self.root, self.ext = self.home / 'repo', self.home / 'outside'
        (self.root / 'tests').mkdir(parents=True); self.ext.mkdir()
        self.env = {k: v for k, v in os.environ.items() if not k.startswith('GITHUB_')}
        self.env.update(HOME=str(self.home), TMPDIR=str(self.home), XDG_RUNTIME_DIR=str(self.home),
                        GIT_NO_REPLACE_OBJECTS='1', CLAUDE_CODE_SESSION_ATTENDED='1',
                        CLAUDE_CODE_ENTRYPOINT='cli', PROBE_DIR=str(self.home / 'trace'),
                        GIT_AUTHOR_NAME='Review', GIT_AUTHOR_EMAIL='review@example.test',
                        GIT_COMMITTER_NAME='Review', GIT_COMMITTER_EMAIL='review@example.test')
        if version == 'stable':
            self.env.pop('SQUEAL_RUNNER_HOST', None)
        else:
            self.env['SQUEAL_RUNNER_HOST'] = str(ROOT / 'binaries' / version / 'host/dist/cli/squeal.mjs')
        (self.home / 'trace').mkdir()
        cfg = {'coverage': {'enabled': False}, 'lint': {'enabled': False},
               'complexity': {'enabled': False}, 'vitest': {'exclude': ['**/*']},
               'nodeTest': [{'name': 'app', 'node': NODE, 'include': ['tests/*.test.mjs']}]}
        self.put('squeal.config.json', json.dumps(cfg)); self.put('package.json', '{"name":"pkg-probe","private":true,"type":"module"}')
        self.put('.gitignore', 'node_modules/\n'); self.install = self.home / 'install'; (self.install / 'pkg').mkdir(parents=True)
        self.package('1', 'one'); (self.root / 'node_modules').symlink_to(self.install)
        self.put('package.json', '{"name":"pkg-probe","private":true,"type":"module","dependencies":{"pkg":"1.0.0"}}')
        ent = {'node_modules/pkg': {'version': '1.0.0', 'resolved': 'https://registry.npmjs.org/pkg/-/pkg-1.0.0.tgz'}}
        self.put('package-lock.json', json.dumps({'name':'pkg-probe','lockfileVersion':3,'requires':True,'packages':{'':{'name':'pkg-probe','dependencies':{'pkg':'1.0.0'}},**ent}}))
        (self.install / '.package-lock.json').write_text(json.dumps({'name':'pkg-probe','lockfileVersion':3,'requires':True,'packages':ent}))
        if os.environ.get('PROBE_INSTALL') == 'pnpm':
            (self.install / '.pnpm').mkdir(exist_ok=True)
            (self.install / '.pnpm/lock.yaml').write_text('lockfileVersion: 9.0\nimporters:\n  .: {}\n')
        self.put('tests/pkg.test.mjs', "import test from 'node:test'; import {value} from 'pkg'; test('pkg',()=>{if(value!=='one')throw Error(value)});\n")
        for args in (['git', 'init', '-qb', 'main'], ['git', 'add', '-A'], ['git', 'commit', '-qm', 'fixture']):
            assert run(args, self.root, self.env)['exit'] == 0
        self.bin = launcher(version)
        self.binary_sha = hashlib.sha256(Path(self.bin[-1]).read_bytes()).hexdigest() if version != 'stable' else hashlib.sha256(Path(self.bin[-1]).read_bytes()).hexdigest()
        wrapper = os.environ.get('SQUEAL_LAUNCHER')
        if wrapper:
            self.bin = [wrapper, *self.bin]

    def put(self, path, text):
        p = self.root / path; p.parent.mkdir(parents=True, exist_ok=True); p.write_text(text)

    def package(self, version, value):
        pkg = self.install / 'pkg'; pkg.mkdir(parents=True, exist_ok=True)
        (pkg / 'package.json').write_text(json.dumps({'name': 'pkg', 'version': version + '.0.0', 'type': 'module', 'exports': './index.mjs'}))
        (pkg / 'index.mjs').write_text(f'export const value={value!r};\n')
        (self.install / '.package-lock.json').write_text(json.dumps({'name':'pkg-probe','lockfileVersion':3,'requires':True,'packages':{'node_modules/pkg':{'version':version+'.0.0','resolved':f'https://registry.npmjs.org/pkg/-/pkg-{version}.0.0.tgz'}}}))
        if (self.install / '.pnpm/lock.yaml').exists():
            (self.install / '.pnpm/lock.yaml').write_text(f'lockfileVersion: 9.0\npackages:\n  pkg@{version}.0.0: {{}}\n')

    def cli(self, *args, timeout=90):
        return run([*self.bin, *args], self.root, self.env, timeout=timeout)

    def hook(self, entry='stop'):
        event = {'stop': 'Stop', 'session-start': 'SessionStart'}[entry]
        packet = {'session_id': self.session, 'cwd': str(self.root), 'hook_event_name': event}
        if event == 'Stop': packet['stop_hook_active'] = False
        if event == 'SessionStart': packet['source'] = 'startup'
        return run([*self.bin, 'hook', 'claude-code', entry], self.root, self.env, json.dumps(packet), 30)

    def sql(self):
        import sqlite3
        db = self.root / '.git/squeal/store.sqlite'
        with sqlite3.connect(f'file:{db}?mode=ro', uri=True) as c:
            c.row_factory = sqlite3.Row
            return [dict(x) for x in c.execute("select c.test_path as path,k.outcome,k.validity from known_states k join checks c on c.id=k.check_id where c.kind='test'")]

    def plain(self):
        return run([NODE, '--test', 'tests/pkg.test.mjs'], self.root, self.env, timeout=30)

    def seccomp(self):
        rows = []
        for pid in Path('/proc').glob('[0-9]*'):
            try:
                cmd = (pid / 'cmdline').read_bytes().replace(b'\0', b' ').decode(errors='ignore')
                if str(self.root) not in cmd: continue
                status = (pid / 'status').read_text(errors='ignore')
                sec = next((line.split('\t', 1)[1].strip() for line in status.splitlines() if line.startswith('Seccomp:')), None)
                rows.append({'pid': int(pid.name), 'seccomp': sec})
            except (FileNotFoundError, PermissionError, ValueError):
                continue
        return rows

    def settle(self):
        end = time.monotonic() + 90
        while time.monotonic() < end:
            db = self.root / '.git/squeal/store.sqlite'
            if db.exists() and all(x['validity'] == 'current' for x in self.sql()) and not self._open_runs(): return self.sql()
            time.sleep(.05)
        raise RuntimeError('package result did not settle')

    def _open_runs(self):
        import sqlite3
        db = self.root / '.git/squeal/store.sqlite'
        with sqlite3.connect(f'file:{db}?mode=ro', uri=True) as c:
            return c.execute('select 1 from runs where ended_at is null or end_state in (\'queued\',\'running\') limit 1').fetchone()

    def mutate(self, kind):
        if kind == 'version': self.package('2', 'two')
        elif kind in ('link-folder', 'link-folder-raised'):
            other = self.home / 'install2'; shutil.copytree(self.install, other)
            if kind == 'link-folder-raised': (other / 'pkg' / 'package.json').write_text(json.dumps({'name':'pkg','version':'2.0.0','type':'module','exports':'./index.mjs'}))
            if kind == 'link-folder-raised': (other / '.package-lock.json').write_text((other / '.package-lock.json').read_text().replace('1.0.0','2.0.0'))
            if kind == 'link-folder-raised' and (other / '.pnpm/lock.yaml').exists():
                (other / '.pnpm/lock.yaml').write_text('lockfileVersion: 9.0\npackages:\n  pkg@2.0.0: {}\n')
            (other / 'pkg' / 'index.mjs').write_text("export const value='two';\n")
            (self.root / 'node_modules').unlink(); (self.root / 'node_modules').symlink_to(other)
        elif kind == 'replace-folder':
            (self.install / 'pkg').rename(self.install / 'old'); self.package('3', 'three')
        elif kind == 'link-outside':
            outside = self.ext / 'index.mjs'; outside.write_text("export const value='outside';\n")
            (self.install / 'pkg' / 'index.mjs').unlink(); (self.install / 'pkg' / 'index.mjs').symlink_to(outside)
        else: raise ValueError(kind)

    def after_change(self):
        points = {}
        began = time.monotonic()
        for seconds in (1, 5, 30):
            deadline = began + seconds
            while time.monotonic() < deadline:
                time.sleep(min(.05, deadline - time.monotonic()))
            points[str(seconds)] = self.sql()
        return points

    def close(self):
        self.cli('stop'); shutil.rmtree(self.home, ignore_errors=True)


def one(version, n, kind, while_stop=False):
    p = PackageCase(version, f'{n}-{kind}')
    try:
        assert p.cli('start')['exit'] == 0; p.hook('session-start'); seccomp = p.seccomp(); p.cli('run', '--all', '--wait', '60000')
        p.settle(); before = p.sql()
        if while_stop:
            proc = sp.Popen([*p.bin, 'hook', 'claude-code', 'stop'], cwd=p.root, env=p.env, stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE, text=True)
            pkt = json.dumps({'session_id': p.session, 'cwd': str(p.root), 'hook_event_name': 'Stop', 'stop_hook_active': False})
            proc.stdin.write(pkt); proc.stdin.close(); proc.stdin = None
            time.sleep(.02); p.mutate(kind); out, err = proc.communicate(timeout=30)
            hook = {'exit': proc.returncode, 'out': out, 'err': err}
        else: p.mutate(kind); hook = p.hook('stop')
        stored = p.after_change(); second_hook = p.hook('stop'); plain = p.plain()
        launcher_probe = None
        wrapper = os.environ.get('SQUEAL_LAUNCHER')
        if wrapper:
            probe = run([wrapper, '/bin/true'], p.root, p.env, timeout=30)
            launcher_probe = probe
        return {'version': version, 'binary_sha': p.binary_sha, 'round': n, 'kind': kind, 'while_stop': while_stop, 'before': before,
                'stored': stored, 'second_hook': second_hook, 'plain': plain, 'hook': hook, 'filter': p.env.get('SECCOMP_ERRNO'),
                'seccomp': seccomp, 'launcher_probe': launcher_probe}
    finally: p.close()


def main():
    kinds = KINDS
    out = ROOT / 'evidence'; out.mkdir(exist_ok=True)
    counts = {}; errors = 0
    for n in range(1, ROUNDS + 1):
        for version in VERSIONS:
            for kind in kinds:
                for while_stop in (False, True):
                    binary_sha = hashlib.sha256(Path(launcher(version)[-1]).read_bytes()).hexdigest()
                    row = {'version': version, 'binary_sha': binary_sha, 'round': n, 'kind': kind, 'while_stop': while_stop}
                    try:
                        row = one(version, n, kind, while_stop=while_stop)
                        stored = next((x for x in row['stored']['30'] if x.get('validity') == 'current'), None)
                        stored_pass = bool(stored and stored.get('outcome') == 'pass')
                        plain_pass = row['plain']['exit'] == 0
                        row['silent_at_30s'] = not bool(row['second_hook'].get('out', '').strip())
                        row['wrong'] = stored_pass != plain_pass
                    except Exception as exc:
                        errors += 1; row['error'] = repr(exc)
                    with (out / 'packages.jsonl').open('a') as f: f.write(json.dumps(row) + '\n')
                    key = (version, kind); counts[key] = counts.get(key, 0) + int(bool(row.get('wrong')))
                    print(json.dumps({'version': version, 'round': n, 'kind': kind, 'while_stop': while_stop,
                                      'wrong': row.get('wrong'), 'error': row.get('error')}), flush=True)
    print('COUNTS', json.dumps({f'{v}:{k}': n for (v, k), n in counts.items()}), flush=True)
    if errors: raise SystemExit(1)

if __name__ == '__main__': main()
