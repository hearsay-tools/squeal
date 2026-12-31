set +e
P=$RUNNER_TEMP/r; mkdir -p $P; R=$RUNNER_TEMP/r8; mkdir -m700 $R; BASE=d3bd53d16cc33ca0f1239de46e3c6c6548f22e3f
t() { l=$1; shift; "$@" >$P/$l.log 2>&1; r=$?; grep -E '^test .*(edited_configuration|configuration_of_the_runner|no_test_reads).* ok|^test result|\.\.\. FAILED|panicked at|^error|^warning' $P/$l.log | cut -c1-300; [ $r = 0 ] || grep -A12 'panicked at\|^error' $P/$l.log | cut -c1-1200 | head -90; return $r; }
D="cargo test --locked --no-fail-fast -p squeal-daemon --features squeal-daemon/dev-harness --lib --"
C="cargo test --locked --no-fail-fast -p squeal-cli --test cli --"
Q=crates/squeal-daemon/src/context/quiet.rs
cargo fmt --check; f=$?
echo OLD; python3 - $Q <<'PY'
import sys
p=sys.argv[1];s=open(p).read()
a=s.index('        let configuration = warning::environments');b=s.index('        let named = |path: &str|')
open(p,'w').write(s[:a]+s[b:])
PY
git diff --stat; t old $D an_edited_configuration --include-ignored; grep -q "an_edited_configuration.*FAILED" $P/old.log; o=$((1-$?)); git checkout -q HEAD -- $Q; git status --short | head -3
echo NEW; t new $D an_edited_configuration a_file_that_no_test_reads --include-ignored; n=$?
[ $n = 0 ] || { echo "RESULT old=$o new=$n fmt=$f"; exit 1; }
(cd ..
git fetch -q origin probe/review-1283-08288439a probe/review-1283-08288439b
git show origin/probe/review-1283-08288439a:.github/p83.py >$R/a.py || git show 7d7dec1753:.github/p83.py >$R/a.py
git show fec8e6beeb:.github/p83.py >$R/b.py; git show fec8e6beeb:.github/trace83.py >$R/trace.py
cp -r test/fixtures/jest/jest-30 $R/jest; (cd $R/jest; pnpm install --frozen-lockfile --ignore-scripts 2>&1 | tail -2)
python3 -m venv $R/py; $R/py/bin/python -m pip install -q pytest); wc -c $R/*.py
export CARGO_PROFILE_DEV_DEBUG=0
hints() { (cd ..; TMPDIR=$R timeout 600 python3 -u $R/$1.py $2 2>&1) >$P/$2.log; grep -E "$3" $P/$2.log | cut -c1-420; }
cargo build --locked -q -p squeal-cli; hints a head '^(PIN|QUIET|COST|ERRORS|Trace|.*Error)'
grep '^HINT' $P/head.log | awk '{print $3,$4,$5,$6,$10,$11,$12}'
all=$(grep '^HINT' $P/head.log | grep -c 'No result for'); true8=$(grep '^HINT' $P/head.log | grep -c 'No result for unused'); lines=$(grep -c '^HINT' $P/head.log)
echo "HINTS lines=$lines all=$all unused=$true8"
t near $D context:: hook_read:: service::boundary:: delivery:: --include-ignored --test-threads=4; d=$?
t cli $C uncovered hook --include-ignored --test-threads=4; w=$?
cargo clippy --locked --workspace --all-targets -- -D warnings 2>&1 | tail -20; c=${PIPESTATUS[0]}
echo WALKS; for s in head2 base2; do
[ $s = head2 ] || git checkout -q $BASE -- crates/squeal-daemon/src
(cd ..; python3 $R/trace.py); TMPDIR=$R cargo build --locked -q -p squeal-cli; hints b $s '^(PIN|PROOF|ERRORS|Trace|.*Error)'
git checkout -q HEAD -- crates; done
walks=$(grep '^PROOF' $P/head2.log | grep -v ' first ' | grep -cE 'full|keys')
echo "RESULT old=$o new=$n fmt=$f near=$d cli=$w clippy=$c hints=$lines/$all/$true8 headwalks=$walks"
[ $o != 0 ] && [ $f$d$w$c$all$true8$walks = 0000880 ]
