#!/usr/bin/env python3
"""Row 032-1066 pilot, temporary: what the `stop` hook of a turn costs, and where.
stop_cost.py <node|vitest> <files> <rest seconds> <rounds> <name>=<program> ...
A program that ends in `dist` is a published stable."""
import hashlib, json, os, re, shutil, sqlite3, statistics, subprocess as sp, sys, tempfile, time
from pathlib import Path

KIND, FILES, REST, ROUNDS = sys.argv[1], int(sys.argv[2]), float(sys.argv[3]), int(sys.argv[4])
PROGRAMS = [a.split('=', 1) for a in sys.argv[5:]]
MODULES, NODE = os.environ.get('MODULES') or str(Path(os.environ.get('GITHUB_WORKSPACE', '.')).resolve() / 'node_modules'), shutil.which('node')
HARNESS = os.environ.get('HARNESS', 'claude-code')
TOOL_EVENT = 'PostToolUse' if HARNESS == 'codex' else 'PostToolBatch'


class Project:
    def __init__(self, name, program):
        self.name, self.program, self.children = name, program, []
        self.home = Path(tempfile.mkdtemp(prefix='sc', dir='/tmp'))
        self.root = self.home / 'r'
        (self.root / 'tests').mkdir(parents=True)
        (self.root / 'src').mkdir()
        self.control = self.home / 'control'
        self.control.mkdir()
        self.env = {'PATH': os.environ['PATH'], 'HOME': str(self.home), 'TMPDIR': str(self.home),
                    'XDG_RUNTIME_DIR': str(self.home), 'CLAUDE_CODE_SESSION_ATTENDED': '1',
                    'CLAUDE_CODE_ENTRYPOINT': 'cli',
                    'PROBE_HOLD': str(self.control),
                    **{f'GIT_{w}_{k}': v for w in ('AUTHOR', 'COMMITTER')
                       for k, v in (('NAME', 'T'), ('EMAIL', 't@example.test'))}}
        if not program.endswith('dist'):
            self.env['SQUEAL_RUNNER_HOST'] = str(Path(program).parent / 'host/dist/cli/squeal.mjs')
        config = {'coverage': {'enabled': False}, 'lint': {'enabled': False}, 'complexity': {'enabled': False}}
        if KIND == 'node':
            config['vitest'] = {'exclude': ['**/*']}
            config['nodeTest'] = [{'name': 'app', 'node': NODE, 'include': ['tests/*.test.mjs']}]
        else:
            self.put('vitest.config.mjs', "export default{test:{include:['tests/*.test.mjs']}};\n")
        self.put('squeal.config.json', json.dumps(config))
        self.put('package.json', '{"name":"p","private":true,"type":"module"}')
        self.put('.gitignore', 'node_modules/\n')
        if os.environ.get('INSTALL') == 'copy':
            sp.run(['cp', '-a', MODULES, str(self.root / 'node_modules')], check=True)
        elif os.environ.get('INSTALL') != 'none':
            # Keep each version's linked tree private; mutations in one leg
            # must never reach the other program.
            private = self.home / 'linked-node_modules'
            sp.run(['cp', '-a', MODULES, str(private)], check=True)
            os.symlink(private, self.root / 'node_modules')
        load = "import test from'node:test';import fs from'node:fs';" if KIND == 'node' else "import{test}from'vitest';import fs from'node:fs';"
        pause = "await new Promise(r=>setTimeout(r,2));" if os.environ.get('RUNNING_STOP') else ''
        shared = "import'../src/shared.mjs';" if os.environ.get('RUNNING_STOP') else ''
        if shared: self.put('src/shared.mjs', 'export const shared=1;\n')
        for n in range(FILES):
            self.source(n, 1)
            self.put(f'tests/t{n:04}.test.mjs', f"{load}import{{value}}from'../src/v{n:04}.mjs';{shared}"
                     f"test('t{n}',async()=>{{while(fs.existsSync(process.env.PROBE_HOLD+'/hold-{n:04}-1'))await new Promise(r=>setTimeout(r,5));{pause}if(value<1)throw Error('wrong value '+value)}});\n")
        for args in (['init', '-qb', 'main'], ['add', '-A'], ['commit', '-qm', 'x']):
            sp.run(['git', *args], cwd=self.root, env=self.env, check=True)

    def put(self, path, text):
        (self.root / path).write_text(text)

    def source(self, n, value):
        self.put(f'src/v{n:04}.mjs', f'export const value={value};\n')

    def hold(self, n, attempt=1):
        (self.control / f'hold-{n:04}-{attempt}').write_text('')

    def release(self, n, attempt=1):
        (self.control / f'hold-{n:04}-{attempt}').unlink(missing_ok=True)

    def args(self, entry):
        if self.program.endswith('dist'):
            directory = Path(self.program) if HARNESS != 'codex' else Path(self.program).parents[1] / 'codex/dist'
            return [NODE, str(directory / f'{entry}.mjs')]
        return [self.program, 'hook', HARNESS, entry]

    def cli_args(self, *args):
        first = [NODE, f'{self.program}/cli/squeal.mjs'] if self.program.endswith('dist') else [self.program]
        return [*first, *args]

    def cli(self, *args):
        return sp.run(self.cli_args(*args), cwd=self.root, env=self.env, capture_output=True, text=True, timeout=900)

    def packet(self, event):
        x = {'session_id': 'aaaaaaaa-0000-4000-8000-000000000001', 'cwd': str(self.root), 'hook_event_name': event}
        x |= {'SessionStart': {'source': 'startup'}, 'Stop': {'stop_hook_active': False},
              'UserPromptSubmit': {'prompt': 'go'}, 'PostToolBatch': {'tool_calls': []},
              'PostToolUse': {'tool_name': 'Edit', 'tool_input': {}}}[event]
        return json.dumps(x)

    def hook(self, event):
        entry = {'SessionStart': 'session-start', 'UserPromptSubmit': 'user-prompt-submit',
                 'PostToolBatch': 'post-tool-batch', 'PostToolUse': 'post-tool-use', 'Stop': 'stop'}[event]
        t = time.monotonic()
        out = sp.run(self.args(entry), cwd=self.root, env=self.env, input=self.packet(event),
                     capture_output=True, text=True, timeout=30)
        return round((time.monotonic() - t) * 1000), out.stdout

    def beside(self):
        """The two other programs of a Stop."""
        for entry in ('stop-slow', 'waiter'):
            p = sp.Popen(self.args(entry), cwd=self.root, env=self.env, stdin=sp.PIPE,
                         stdout=sp.DEVNULL, stderr=sp.DEVNULL, text=True)
            p.stdin.write(self.packet('Stop'))
            p.stdin.close()
            self.children.append(p)

    def end_beside(self):
        for p in self.children:
            p.terminate()
            p.wait(10)
        self.children = []

    def sql(self, query):
        with sqlite3.connect(f'file:{self.root}/.git/squeal/store.sqlite?mode=ro', uri=True, timeout=5) as c:
            return c.execute(query).fetchall()

    def settled(self, path, value):
        """The result of `path` is there and no run goes on."""
        end = time.monotonic() + (600 if FILES >= 2000 else 120)
        while time.monotonic() < end:
            rows = self.sql("select k.outcome from known_states k join checks c on c.id=k.check_id "
                            f"where c.kind='test' and k.validity='current' and c.test_path='{path}'")
            if rows and all(r[0] == value for r in rows) and not self.sql("select 1 from runs where ended_at is null or end_state in ('queued','running')"):
                status = self.cli('status', '--json')
                if status.returncode: raise RuntimeError(status.stderr)
                phase = json.loads(status.stdout).get('testFilesByPhase') or {}
                if not phase.get('running') and not phase.get('queued'): return
            time.sleep(.05)
        raise RuntimeError(f'{self.name}: {path} is not {value}: {self.cli("status").stdout[-1500:]}')

    def log(self):
        return {f: f.read_text(errors='replace') for f in (self.root / '.git/squeal').rglob('*.log')}

    def close(self):
        self.end_beside()
        self.cli('stop')
        shutil.rmtree(self.home, ignore_errors=True)


def stops(p, label, count, told, gap=0, trio=False):
    """One after another. `told` keeps what the log says of each."""
    ms = []
    for n in range(count):
        before = p.log() if told is not None else {}
        running = p.sql("select count(*) from runs where ended_at is null or end_state in ('queued','running')")[0][0]
        if trio:
            p.beside()
        took, out = p.hook('Stop')
        if trio:
            time.sleep(.3)
            p.end_beside()
        ms.append(took)
        if told is not None and (n in (0, 1, count - 1)):
            told.append((f'{label} #{n + 1} {took} ms running={running} {"told" if out.strip() else "silent"}', ''.join(t[len(before.get(f, '')):] for f, t in p.log().items())))
        time.sleep(gap)
    return ms


def main():
    times, detail = {}, {}
    projects = [Project(name, program) for name, program in PROGRAMS]
    for name, program in PROGRAMS:
        binary = Path(program) if not program.endswith('dist') else Path(program) / 'cli/squeal.mjs'
        print(f'BINARY_SHA {name} {hashlib.sha256(binary.read_bytes()).hexdigest()}')
    try:
        for p in projects:
            assert p.cli('start').returncode == 0
            if os.environ.get('ALL'):
                r = p.cli('run', '--all', '--force')
                print('ALL', p.name, r.returncode, (r.stdout + r.stderr)[-300:].replace('\n', ' | '))
                end = time.monotonic() + 900
                query = "select count(*) from known_states where validity='current' and outcome='pass'"
                while p.sql(query)[0][0] < FILES and time.monotonic() < end:
                    time.sleep(1)
                print('current', p.sql(query)[0][0])
            p.hook('SessionStart')
            p.hook('UserPromptSubmit')
            p.source(0, 2)
        for p in projects:
            p.settled('tests/t0000.test.mjs', 'pass')
            p.hook(TOOL_EVENT)
        # One cell keeps a full pass running beside the Stop programs. The
        # process is joined before the project is closed, so its result is part
        # of the raw evidence rather than an orphaned background run.
        if os.environ.get('RUNNING_PASS'):
            for p in projects:
                full_log = p.home / 'full-pass.log'
                full = sp.Popen(p.cli_args('run', '--all', '--force'), cwd=p.root, env=p.env,
                                stdout=full_log.open('w'), stderr=sp.STDOUT, text=True)
                ms = stops(p, 'beside running full pass', 2, None, trio=True)
                print(f'RUNNING_PASS {p.name} {ms}')
                full.wait(timeout=900)
                if full.returncode != 0:
                    raise RuntimeError(f'full pass failed for {p.name}: {full.returncode}')
        for n in range(1, ROUNDS + 1):
            turn = projects[n % len(projects):] + projects[:n % len(projects)]
            def add(p, what, ms):
                times.setdefault((what, p.name), []).extend(ms)
            told = {p.name: detail.setdefault(p.name, []) if n == ROUNDS else None for p in projects}
            for p in turn:
                p.hook('UserPromptSubmit')
                p.source(1, n + 1)
                time.sleep(.3)
                add(p, '1 right after an edit', stops(p, 'right after an edit', 1, told[p.name]))
            for p in turn:
                p.settled('tests/t0001.test.mjs', 'pass')
                p.hook(TOOL_EVENT)
            time.sleep(REST)
            for p in turn:
                p.hook('UserPromptSubmit')
                ms = stops(p, f'after {REST:.0f} s of rest', 12, told[p.name])
                add(p, '2 rested, first', ms[:1])
                add(p, '3 rested, second', ms[1:2])
                add(p, '4 rested, third to twelfth', ms[2:])
                p.hook('UserPromptSubmit')
                add(p, '5 rested, with stop-slow and waiter', stops(p, 'trio', 2, told[p.name], trio=True))
        for (what, name), ms in sorted(times.items()):
            ms.sort()
            print(f'TIME {KIND} {FILES} | {what} | {name} | n {len(ms)} median {statistics.median(ms):.0f}'
                  f' min {ms[0]} max {ms[-1]} ms')
        for name, rows in detail.items():
            for label, lines in rows:
                lines = [l for l in lines.splitlines() if 'STOPX' in l or 'slow hook, stop' in l]
                if lines:
                    print(f'== {KIND} {FILES} {name} {label}')
                    print('\n'.join(re.sub(r'^.*?(STOPX |slow hook)', r'  \1', l) for l in lines[:60]))
    finally:
        for p in projects:
            p.close()


if __name__ == '__main__':
    main()
