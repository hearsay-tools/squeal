#!/bin/bash
# 032-1413: the scene the_next_daemon_confirms_no_walk_again, in rust/.
# 1. As it is, 20 times alone and 20 times with the others of its file.
# 2. How long after the installation does the runner begin, and what then:
#    with the wait and without it, by turns on this machine.
# 3. No list gets a mark: the scene has to be red.
T=the_next_daemon_confirms_no_walk_again
F=crates/squeal-cli/tests/run/shared_walks.rs
M=crates/squeal-engine/src/assembly/shared_walks
LOOK=$RUNNER_TEMP/look
rc=0
bin() { cargo build -q --locked -p squeal-cli || exit 1; export SQUEAL_BIN=$PWD/target/debug/squeal; }
once() { timeout 900 cargo test -q --locked -p squeal-cli -- --ignored --test-threads=1 "$1" > "$RUNNER_TEMP/out" 2>&1; }
times() { # name, filter, how often
  ok=0; bad=0; n=0
  for _ in $(seq "$3"); do
    if once "$2"; then ok=$((ok+1)); else bad=$((bad+1)); grep -E "^error|panicked|FAILED" -A2 "$RUNNER_TEMP/out" | cut -c1-400 | head -12; fi
  done
  grep "test result: [^0]*[1-9][0-9]* passed\|test result: FAILED" "$RUNNER_TEMP/out" | tail -2
  echo "=== SCENE $1: $ok passed, $bad failed"
}
lscpu | grep "Model name"
bin
if [ "$1" = file ]; then
  times "in the file" shared_walks:: 20; [ $bad = 0 ] || rc=1
  exit $rc
fi
times "alone" $T 20; [ $bad = 0 ] || rc=1

python3 -I - $M "$LOOK" <<'PY'
import sys
d, look = sys.argv[1:]
def sub(f, a, b):
    s = open(d + f).read()
    assert s.count(a) == 1, (f, a, s.count(a))
    open(d + f, 'w').write(s.replace(a, b))
sub('/print.rs', '            newest = newest.max(answer.changed);', '''            if answer.changed > newest { NEWEST.with(|n| *n.borrow_mut() = match &self.asks[at] { Ask::Near(p) => format!("near {p}"), Ask::Folder(p) => format!("folder {p}"), Ask::Bytes(p) => format!("bytes {p}"), Ask::Package(a, b) => format!("package {a} {b}") }); }
            newest = newest.max(answer.changed);''')
s = open(d + '/print.rs').read()
open(d + '/print.rs', 'w').write(s + '\nthread_local! { pub(super) static NEWEST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; }\n')
a = '            let old = changed.max(tree.newest) < asked.runner;'
sub('/mod.rs', a, a + '''
            {
                use std::io::Write as _;
                let begun = asked.runner + STEP_NS;
                let mut f = std::fs::OpenOptions::new().create(true).append(true).open("%s").unwrap();
                let _ = writeln!(f, "LOOK old {old} first {}: the runner began {} ms after the newest change of the worktree, {} ms after that of the list, {:?}", first.get(&asked.runner).is_some_and(same), (begun - tree.newest) / 1_000_000, (begun - changed) / 1_000_000, print::NEWEST.with(|n| n.borrow().clone()));
            }''' % look)
PY
bin
for k in 1 2 3 4 5 6 7 8; do
  for w in with without; do
    cp $F "$RUNNER_TEMP/scene.rs"
    [ $w = with ] || sed -i '/from_millis(200)/d' $F
    rm -f "$LOOK"
    if once $T; then r=green; else r=red; fi
    grep -E "^error" -A6 "$RUNNER_TEMP/out" | head -20
    echo "=== GAP $k $w the wait: $r"
    sort "$LOOK" | uniq -c | cut -c1-300 | head -12
    cp "$RUNNER_TEMP/scene.rs" $F
  done
done
git checkout -q -- crates

sed -i 's/let old = changed.max(tree.newest) < asked.runner;/let old = false \&\& changed.max(tree.newest) < asked.runner;/' $M/mod.rs
git diff --stat | tail -1
git diff --quiet -- crates && { echo "NO MUTATION"; rc=1; }
bin
times "no list gets a mark" $T 3; [ $bad = 3 ] || rc=1
git checkout -q -- crates
exit $rc
