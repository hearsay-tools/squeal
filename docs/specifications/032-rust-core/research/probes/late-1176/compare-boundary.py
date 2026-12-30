"""Isolated diagnostic: unchanged test assertions, hook replies and five paired runs."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time

BASE = '53a04aa2f034fd6202e29e8ad9ab3deab02c5ea5'
HEAD = 'c9f65b51253766db53e5015f638ff5156fd65de1'
TESTS = {
    'held-before': 'late::an_edit_begins_while_the_store_is_held',
    'busy-first-failure': 'busy::own_proof::after_edit::a_first_pass_beside_the_fix_is_marked_and_its_failure_is_told_once',
    'recovery-repeat': 'post_edit::post_edit_hook_beside_a_flight_speaks_a_proven_recovery_once',
}
PREFIX = 'service::faults::hooks_test::driver::boundary::live::'
REL = Path('rust/crates/squeal-daemon/tests/service')


def replace(path, old, new):
    source = path.read_text()
    assert source.count(old) == 1, (path, source.count(old))
    path.write_text(source.replace(old, new))


def trace(reply, via, elapsed):
    return '''
    eprintln!("PAIR_HOOK\\t{}\\t{}\\t{}\\t{}", "''' + via + '''", ''' + elapsed + ''',
        squeal_json::to_string(&hook.encode().unwrap()),
        match &''' + reply + ''' {
            Ok(value) => squeal_json::to_string(value),
            Err(err) => format!("REFUSAL:{err:?}"),
        });
'''


def instrument(root):
    path = root / REL / 'boundary.rs'
    old = '''fn call(f: &Fixture, id: &str, hook: Hook) -> Result<Reply, Refusal> {
    let v = f.service.dispatch('''
    new = old.replace('    let v', '    let measured = Instant::now();\n    let v')
    replace(path, old, new)
    old = '''        end(),
    )?;
    Ok(Reply::decode(&v).unwrap())
}'''
    new = '''        end(),
    );''' + trace('v', 'call', 'measured.elapsed().as_micros()') + '''    let v = v?;
    Ok(Reply::decode(&v).unwrap())
}'''
    replace(path, old, new)
    path = root / REL / 'boundary/settling_tree.rs'
    old = '''        let v = f.service.dispatch(request, Instant::now() + time)?;
        Ok(Reply::decode(&v).unwrap())'''
    new = '''        let measured = Instant::now();
        let v = f.service.dispatch(request, measured + time);''' + trace('v', 'tree', 'measured.elapsed().as_micros()') + '''        let v = v?;
        Ok(Reply::decode(&v).unwrap())'''
    replace(path, old, new)
    path = root / REL / 'boundary/busy.rs'
    old = '''    let took = began.elapsed();
    match Reply::decode(&reply.unwrap_or_else'''
    new = '''    let took = began.elapsed();''' + trace('reply', 'busy', 'took.as_micros()') + '''    match Reply::decode(&reply.unwrap_or_else'''
    replace(path, old, new)


def main():
    head, base, out = map(Path, sys.argv[1:])
    out.mkdir(parents=True, exist_ok=True)
    sides = {'base': base, 'head': head}
    # Use the same intended-progress fixtures on both exact product trees.
    for name in ['boundary/late.rs', 'boundary/late_bookkeeping.rs', 'boundary/busy/after_edit.rs', 'boundary/post_edit.rs']:
        (base / REL / name).write_text((head / REL / name).read_text())
    for side, root in sides.items():
        instrument(root)
        changed = subprocess.check_output(['git', 'diff', '--name-only', '--', 'rust'], cwd=root, text=True).splitlines()
        assert changed and all('/tests/' in name for name in changed), changed
        (out / f'{side}-instrumentation.diff').write_text(subprocess.check_output(['git', 'diff', '--', 'rust'], cwd=root, text=True))
        cmd = ['cargo', 'test', '--locked', '-p', 'squeal-daemon', '--features', 'daemon-allocator', '--lib', '--no-run']
        with (out / f'{side}-build.log').open('w') as log:
            built = subprocess.run(cmd, cwd=root / 'rust', stdout=log, stderr=subprocess.STDOUT)
        print(json.dumps({'build': side, 'exit': built.returncode}), flush=True)
        if built.returncode:
            print((out / f'{side}-build.log').read_text(), flush=True)
            return 2
    rows = []
    for repeat in range(1, 6):
        # Alternate order, retaining the same runner, toolchain and environment.
        for side in (['base', 'head'] if repeat % 2 else ['head', 'base']):
            for short, suffix in TESTS.items():
                path = out / f'{repeat}-{side}-{short}.log'
                cmd = ['cargo', 'test', '--locked', '-p', 'squeal-daemon', '--features', 'daemon-allocator', '--lib', '--', PREFIX + suffix, '--exact', '--include-ignored', '--test-threads=1', '--nocapture']
                began = time.monotonic()
                try:
                    with path.open('w') as log:
                        result = subprocess.run(cmd, cwd=sides[side] / 'rust', stdout=log, stderr=subprocess.STDOUT, timeout=180)
                    code = result.returncode
                except subprocess.TimeoutExpired:
                    code = 124
                source = path.read_text()
                hooks = []
                for line in source.splitlines():
                    if 'PAIR_HOOK\t' not in line:
                        continue
                    raw = line.split('PAIR_HOOK\t', 1)[1]
                    via, elapsed, request, reply = raw.split('\t', 3)
                    hooks.append({'via': via, 'elapsedUs': int(elapsed), 'request': json.loads(request), 'reply': reply if reply.startswith('REFUSAL:') else json.loads(reply)})
                hookpath = out / f'{repeat}-{side}-{short}.hooks.jsonl'
                hookpath.write_text(''.join(json.dumps(h, ensure_ascii=False) + '\n' for h in hooks))
                row = {'repeat': repeat, 'side': side, 'commit': BASE if side == 'base' else HEAD, 'test': short, 'exit': code, 'seconds': round(time.monotonic() - began, 3), 'selectedOne': 'running 1 test\n' in source, 'hookCount': len(hooks), 'log': path.name, 'hooks': hookpath.name}
                rows.append(row)
                (out / 'rows.jsonl').write_text(''.join(json.dumps(r) + '\n' for r in rows))
                print(json.dumps(row), flush=True)
                if not row['selectedOne'] or not hooks:
                    print(source, flush=True)
                    return 3
    # Behavior failures are recorded in rows, never converted into parity by the wrapper.
    print('PAIR_COMPLETE=30', flush=True)
    for side, root in sides.items():
        path = out / f'timing-{side}.log'
        cmd = ['cargo', 'test', '--locked', '-p', 'squeal-daemon', '--features', 'daemon-allocator', '--lib', '--', PREFIX + 'late::bookkeeping::bookkeeping_hook_times_with_free_and_held_store', '--exact', '--include-ignored', '--test-threads=1', '--nocapture']
        with path.open('w') as log:
            result = subprocess.run(cmd, cwd=root / 'rust', stdout=log, stderr=subprocess.STDOUT, timeout=300)
        samples = []
        for line in path.read_text().splitlines():
            if 'HOOK_COST\t' not in line:
                continue
            kind, held, sample, micros, reply = line.split('HOOK_COST\t', 1)[1].split('\t', 4)
            samples.append({'side':side,'hook':kind,'held':held=='true','sample':int(sample),'elapsedUs':int(micros),'reply':reply if reply.startswith('REFUSAL:') else json.loads(reply)})
        (out / f'timing-{side}.jsonl').write_text(''.join(json.dumps(s) + '\n' for s in samples))
        print(json.dumps({'timing':side,'exit':result.returncode,'samples':len(samples)}),flush=True)
        if result.returncode or len(samples) != 120:
            print(path.read_text(),flush=True)
            return 4
    print('TIMING_COMPLETE=240',flush=True)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
