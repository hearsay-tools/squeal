set -uo pipefail
cd rust; DEV=$(command -v node); bad=0
both(){ # <times> <command...>
  local n=$1; shift
  for node in "$FLOOR" "$DEV"; do
    [ "$node" = "$FLOOR" ] && peer=$DEV || peer=$FLOOR
    for i in $(seq "$n"); do PATH="${node%/*}:$PATH" SQUEAL_NODE=$node SQUEAL_PEER_NODE=$peer "$@" 2>&1 | grep -vE "^\s+(Compiling|Running|Finished)|^$|\.\.\. (ok|ignored)$" || bad=1; [ "${PIPESTATUS[0]}" = 0 ] || bad=1; done
  done; }
change(){ python3 - "$@" <<'P'
import sys; f,a,b=sys.argv[1:]; s=open(f).read(); assert s.count(a)==1,s.count(a); open(f,'w').write(s.replace(a,b))
P
}
held="cargo test --locked -p squeal-daemon --features dev-harness --lib -- held:: --ignored --test-threads=1"
crowd="cargo test --locked -p squeal-cli --test cli -- status_wait::crowd:: --test-threads=1"
case $PART in
  sched) cargo fmt --check || bad=1; cargo clippy --locked -p squeal-scheduler --all-targets -- -D warnings 2>&1 | tail -20; [ ${PIPESTATUS[0]} = 0 ] || bad=1; cargo test --locked -p squeal-scheduler 2>&1 | grep -E "test result|FAILED|many_named|panicked" ; [ ${PIPESTATUS[0]} = 0 ] || bad=1;;
  vitest) sed -i 's/^    (w.lane, w.part, w.slot) = (LANE, part, Some(1));/    (w.lane, w.part, w.slot) = (LANE, part, None);/' crates/squeal-scheduler/tests/lanes.rs; sed -i 's/    assert!(slots.iter().all(|run| run.kind == Kind::Backlog));\n    s.enqueue(2/    s.enqueue(2/' crates/squeal-scheduler/tests/lanes.rs; cargo test --locked -p squeal-scheduler --test lanes an_edit_goes_before 2>&1 | grep -E "left|right|lanes.rs:|test result|^error"; true;;
  lint) cargo fmt --check || bad=1; cargo clippy --locked --workspace --all-targets --features squeal-daemon/dev-harness -- -D warnings 2>&1 | tail -40 || bad=1;;
  engine) both 3 cargo test --locked -p squeal-engine --test assembly -- gathered:: --include-ignored --test-threads=2; both 1 cargo test --locked -p squeal-scheduler;;
  held) both 3 $held;;
  crowd) both 3 $crowd;;
  last-*) if [[ $PART = last-base* ]]; then git checkout -q 9c9420acff -- crates; git log -1 --format=%h 9c9420acff; fi
    cargo test --locked -p squeal-cli --test cli --no-run 2>&1 | tail -3
    export PATH="${FLOOR%/*}:$PATH" SQUEAL_NODE=$FLOOR SQUEAL_PEER_NODE=$DEV
    for i in $(seq 12); do cargo test --locked -p squeal-cli --test cli -- status_wait::boundary:: --include-ignored --test-threads=2 2>&1 | grep -E "test result|FAILED|^released|first observed" | cut -c1-200; done;;
  waits) both 1 cargo test --locked -p squeal-cli --test cli -- status_wait:: --include-ignored --test-threads=2;;
  wrong-broad) change crates/squeal-scheduler/src/broad.rs "slots.count() > RUNS * self.slots()" "slots.count() > usize::MAX - RUNS"; cargo test --locked -p squeal-scheduler --test lanes 2>&1 | grep -E "left|right|lanes.rs:|FAILED|^error"; [ ${PIPESTATUS[0]} = 0 ] || bad=1; echo "WRONG VERSION: red expected, got bad=$bad"; [ $bad = 1 ] && exit 0 || exit 1;;
  fixture-*) both 10 cargo test --locked -p squeal-cli --test cli -- run::rests::a_file_of_a_manual run::rests::a_file_of_a_commit run::rests::run_all --include-ignored --test-threads=1;;
  moved|moved-base) [ $PART = moved ] || git checkout -q d0e83526b5 -- crates/squeal-cli/src
    cargo test --locked -p squeal-cli --test cli --no-run 2>&1 | tail -30
    both 5 cargo test --locked -p squeal-cli --test cli -- a_change_before_the_checkpoint a_test_that_moves_its_own_key_ends_a_checkpoint --include-ignored --test-threads=1;;
  runs) both 1 cargo test --locked -p squeal-cli --test cli -- run:: --include-ignored --test-threads=2;;
  linux-*) cargo test --locked -p squeal-engine --test assembly --no-run 2>&1 | tail -5; both 13 cargo test --locked -p squeal-engine --test assembly -- gathered::of_many_named --include-ignored --test-threads=1;;
  mac-*) cargo test --locked -p squeal-engine --test assembly --no-run 2>&1 | tail -5; both 17 cargo test --locked -p squeal-engine --test assembly -- gathered::of_many_named --include-ignored --test-threads=1;;
  old-*) git checkout -q d0e83526b5 -- crates/squeal-engine/tests/assembly/gathered.rs
    [ $PART != old-slow ] || change crates/squeal-engine/tests/assembly/gathered.rs "            e.ack(token).unwrap();
        }
        std::thread::sleep(Duration::from_millis(3));
    };
    let mut told = vec![];" "            e.ack(token).unwrap();
        }
        std::thread::sleep(Duration::from_millis(400));
    };
    let mut told = vec![];"
    change crates/squeal-engine/src/assembly/gather.rs "        let first = self.flights.first();
        first.is_some_and" "        let first = self.flights.first();
        for (i, f) in self.flights.iter().enumerate() { eprintln!(\"TRACE {i} {} ended={} waits={} slot={} edit={} routed={} barred={}\", f.files[0].path, !f.active(), f.waits, self.scheduler.in_slot(f.tier.id), self.scheduler.is_edit(f.tier.id), f.routed, f.bar_all || !f.barred.is_empty()); }
        eprintln!(\"TRACE --\");
        first.is_some_and"
    cargo test --locked -p squeal-engine --test assembly --no-run 2>&1 | tail -30
    n=25; [ $PART != old-slow ] || n=2; both $n cargo test --locked -p squeal-engine --test assembly -- gathered::of_many_named --include-ignored --test-threads=1;;
  wrong-any) change crates/squeal-engine/src/assembly/gather.rs "all(|b| batches.contains(&b))" "all(|b| b == u64::MAX && batches.contains(&b))"; cargo test --locked -p squeal-engine --test assembly --no-run 2>&1 | tail -30; [ ${PIPESTATUS[0]} = 0 ] || exit 1; both 1 cargo test --locked -p squeal-engine --test assembly -- gathered:: --include-ignored --test-threads=2; echo "WRONG VERSION: red expected, got bad=$bad"; [ $bad = 1 ] && exit 0 || exit 1;;
  wrong-never) change crates/squeal-engine/src/assembly/gather.rs "&& self.scheduler.batches_of(id).all(|b| batches.contains(&b))" ""; cargo test --locked -p squeal-engine --test assembly --no-run 2>&1 | tail -30; [ ${PIPESTATUS[0]} = 0 ] || exit 1; both 1 cargo test --locked -p squeal-engine --test assembly -- gathered:: --include-ignored --test-threads=2; echo "WRONG VERSION: red expected, got bad=$bad"; [ $bad = 1 ] && exit 0 || exit 1;;
  wrong-batch) change crates/squeal-engine/src/assembly/gather.rs "all(|b| batches.contains(&b))" "all(|b| b == u64::MAX && batches.contains(&b))"; cargo test --locked -p squeal-engine --test assembly --no-run 2>&1 | tail -30; [ ${PIPESTATUS[0]} = 0 ] || exit 1; both 1 cargo test --locked -p squeal-engine --test assembly -- gathered:: --include-ignored --test-threads=2; echo "WRONG VERSION: red expected, got bad=$bad"; [ $bad = 1 ] && exit 0 || exit 1;;
  wrong-question) change crates/squeal-engine/src/assembly/gather.rs "&& !files.iter().any(goes_on)" "&& (true || !files.iter().any(goes_on))"; cargo test --locked -p squeal-engine --test assembly --no-run 2>&1 | tail -30; [ ${PIPESTATUS[0]} = 0 ] || exit 1; both 1 cargo test --locked -p squeal-engine --test assembly -- gathered:: --include-ignored --test-threads=2; echo "WRONG VERSION: red expected, got bad=$bad"; [ $bad = 1 ] && exit 0 || exit 1;;
  wrong-phase) change crates/squeal-engine/src/assembly/status.rs "&& phase == Some(Phase::Settled)" ""; cargo test --locked -p squeal-daemon --features dev-harness --lib --no-run 2>&1 | tail -30; [ ${PIPESTATUS[0]} = 0 ] || exit 1; both 1 $held; echo "WRONG VERSION: red expected, got bad=$bad"; [ $bad = 1 ] && exit 0 || exit 1;;
  wrong-guard) change crates/squeal-daemon/src/registration/analysis/checkpoint.rs "!c.judging" "!c.settling"; cargo test --locked -p squeal-cli --test cli --no-run 2>&1 | tail -30; [ ${PIPESTATUS[0]} = 0 ] || exit 1; both 1 $crowd; echo "WRONG VERSION: red expected, got bad=$bad"; [ $bad = 1 ] && exit 0 || exit 1;;
  *) export MODE=${PART#*-}; [[ $MODE = edit* ]] && ROUNDS="1 2 3"; cargo build --release --locked -p squeal-cli 2>&1 | tail -1
    cd ..; mkdir -p tools work; echo '{"private":true,"dependencies":{"vitest":"5.0.3","jest":"29.7.0"}}' > tools/package.json; (cd tools && pnpm install --ignore-workspace >/dev/null 2>&1); ls tools/node_modules
    chmod +x binaries/*/squeal; mkdir -p binaries/new; cp rust/target/release/squeal binaries/new/; cp -r plugins/claude-code/dist binaries/new/dist
    mv binaries/release-base binaries/base; mv binaries/release-head binaries/head
    export REPO=$PWD WORK=$PWD/../w NM=$PWD/tools/node_modules; mkdir -p "$WORK"
    for round in ${ROUNDS:-1 2}; do for V in ${VS:-base head new}; do export V HOSTJS=$PWD/binaries/$V/dist/cli/squeal.mjs
      timeout 330 python3 .github/held/waits.py $PWD/binaries/$V/squeal 800 90 ${PART%-*} | grep -E "ROW|start [^0]" || bad=1; done; done;;
esac
exit $bad
