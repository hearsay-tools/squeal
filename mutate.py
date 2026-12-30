"""Lets one reader at a time take the row's own revision again: a test has to fail."""
import re, subprocess, sys
D = 'crates/squeal-daemon/src/'
SITES = [('status and all clients', 'crates/squeal-store/src/repos/test_files.rs', '{KEY_REVISION} AS revision', 'revision'),
         ('guard of a message, some files', D + 'results/history.rs', '{KEY_REVISION}', 'revision', 0),
         ('guard of a message, all files', D + 'results/history.rs', '{KEY_REVISION}', 'revision', 1),
         ('files a message names', D + 'test_news/told.rs', '{KEY_REVISION}', 'revision'),
         ('mark of the owner', D + 'hook_read/owner/durable.rs', '{KEY_REVISION}', 'k.revision'),
         ('own proof', D + 'hook_read/own_proof.rs', '{KEY_REVISION}', 'k.revision', None),
         ('writer: no row of its own', D + 'inventory/mod.rs', 'if !self.partial {\n            crate::ledger::listed', 'if false {\n            crate::ledger::listed'),
         ('writer: pending rows left too', D + 'inventory/mod.rs', ' || entry.pending.is_some();', ';'),
         ('writer: rows without a key left too', D + 'inventory/mod.rs', ' || entry.key.is_none() ||', ' ||')]
F = ['-p', 'squeal-daemon', '--features', 'dev-harness']
RUNS = [['-p', 'squeal-store', '--test', 'test_files', '--'],
        [*F, '--lib', '--', 'test_news::', 'inventory::', 'results::', 'boundary::'],
        [*F, '--test', 'store_and_engine', '--', 'growth::', '--include-ignored', '--test-threads=2']]
n = int(sys.argv[1]); name, file, old, new, *nth = SITES[n]
text = open(file).read(); assert old in text, (file, old)
if nth and nth[0] is not None:
    parts = text.split(old); assert len(parts) == 3
    text = parts[0] + (new if nth[0] == 0 else old) + parts[1] + (new if nth[0] == 1 else old) + parts[2]
else:
    text = text.replace(old, new)
text = text.replace('use squeal_store::repos::KEY_REVISION;\n', '#[allow(unused_imports)]\nuse squeal_store::repos::KEY_REVISION;\n')
open(file, 'w').write(text)
caught = []
for args in RUNS:
    p = subprocess.run(['cargo', 'test', '--locked', '--no-fail-fast', *args], capture_output=True, text=True)
    failed = re.findall(r'^test (\S+) .*FAILED|^test (\S+) \.\.\. FAILED', p.stdout, re.M)
    failed = re.findall(r'^    (\S+::\S+|\w+)$', p.stdout.split('failures:')[-1], re.M) if 'failures:' in p.stdout else []
    print('RUN', name, args[1:4], p.returncode, len(failed), failed[:6], re.findall(r'test result: [^;]*; \d+ failed', p.stdout), '' if p.returncode in (0, 101) and 'test result' in p.stdout else p.stderr[-1500:], flush=True)
    caught += failed
print('MUTANT', name, 'caught by' if caught else 'NOT CAUGHT', len(caught), caught[:8])
sys.exit(not caught)
