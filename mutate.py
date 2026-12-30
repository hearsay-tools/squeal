"""Takes `.no_observations()` from one writer at a time: its own test has to fail."""
import re, subprocess, sys
S = 'crates/squeal-daemon/src/'
SITES = [('session end', 'lifecycle/departure.rs', 0, 'a_session_in_another'), ('session that left', 'lifecycle/departure.rs', 1, 'a_session_in_another'),
         ('first Stop', 'lifecycle/sides.rs', 0, 'a_session_in_another'), ('call beside', 'receipts/mod.rs', 0, 'a_session_in_another'),
         ('given up', 'journal/mod.rs', 0, 'a_session_in_another'), ('stopped mark', 'hook_presence/legacy.rs', 0, 'the_mark_of'),
         ('command hold', 'registration/remote/store.rs', 0, 'the_hold_of'), ('retry', 'registration/drive/retries.rs', 0, 'a_full_run_leaves'),
         ('slots', 'registration/drive/host_slots.rs', 0, 'a_full_run_leaves'), ('run begins', 'registration/drive/checkpoint/store.rs', 0, 'a_full_run_leaves'),
         ('run ends', 'registration/drive/checkpoint/store.rs', 1, 'a_full_run_leaves'), ('run taken up', 'registration/drive/checkpoint/owed.rs', 1, 'a_full_run_leaves'),
         ('run saved', 'registration/drive/checkpoint/owed.rs', 2, 'a_full_run_leaves')]
part, parts = map(int, sys.argv[1:3]); bad = 0
for name, file, nth, test in SITES[part::parts]:
    text = open(S + file).read()
    at = [m.span() for m in re.finditer(r'\s*\.no_observations\(\)', text)][nth]
    open(S + file, 'w').write(text[:at[0]] + text[at[1]:])
    p = subprocess.run(['cargo', 'test', '--locked', '-p', 'squeal-daemon', '--features', 'dev-harness', '--lib', '--', test, '--include-ignored', '--test-threads=1'], capture_output=True, text=True)
    open(S + file, 'w').write(text)
    said = re.findall(r"panicked at [^\n]*\n[^\n]*", p.stdout + p.stderr)
    red = 'test result: FAILED. 0 passed; 1 failed' in p.stdout
    bad += not red
    print('MUTANT', name, 'caught' if red else 'NOT CAUGHT', said[:1] or (p.stdout + p.stderr)[-600:], flush=True)
sys.exit(bool(bad))
