set +e
P=$RUNNER_TEMP/r; mkdir -p $P
if [ "$1" = old ]; then git fetch -q origin probe/1021-old66; git checkout -q ce79f9652a69bbcfc2234b6697b4a22fbddbe453 -- crates; fi
python3 - <<'X'
p='crates/squeal-daemon/src/writer/mod.rs';s=open(p).read();i=s.index('pub fn submit');j=s.index('{\n',i)+2
s=s[:j]+'''        if std::env::var_os("WHO").is_some() {
            let b = std::backtrace::Backtrace::force_capture().to_string();
            let b: Vec<_> = b.lines().filter(|l| l.contains("squeal_daemon::")).take(7).map(|l| l.trim().chars().take(110).collect::<String>()).collect();
            eprintln!("WHO {} {} {b:?}", job.kind(), self.stats().busy_attempts);
        }
'''+s[j:];open(p,'w').write(s)
p='crates/squeal-daemon/src/registration/../../tests/registration/faults.rs';s=open(p).read()
s=s.replace('''    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    submit.send''','''    eprintln!("WHO locked");
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    submit.send''',1);open(p,'w').write(s)
X
cargo test --locked -p squeal-daemon --features squeal-daemon/dev-harness --lib --no-run >$P/build 2>&1; tail -3 $P/build
B=$PWD/$(sed -n 's/.*Executable.*(\(.*\))$/\1/p' $P/build); [ -x "$B" ] || exit 1; cd crates/squeal-daemon
one() { WHO=1 timeout 60 $1 retirement_saves_a_result_that_was_rolled_back --include-ignored --nocapture >$2/$3.out 2>&1 && grep -q "1 passed" $2/$3.out && echo ok || echo bad $3; }
export -f one
b=$(date +%s); seq 120 | xargs -P 8 -I{} bash -c "one $B $P {}" >$P/all; echo "$1 seconds $(( $(date +%s)-b ))"
sort $P/all | sed 's/ .*//' | uniq -c
echo GOOD; grep -h WHO $P/$( comm -23 <(seq 120|sort) <(sed -n 's/bad //p' $P/all|sort) | head -1).out | cut -c1-900
for x in $(sed -n 's/bad //p' $P/all | head -3); do echo BAD $x; grep -hE 'WHO|panicked|left|right' $P/$x.out | cut -c1-900; done
true
