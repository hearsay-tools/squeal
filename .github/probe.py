p="crates/squeal-daemon/tests/service/pin_entry/admission.rs"; t=open(p).read()
a="""    wait(|| {
        handle
            .last()
            .is_ok_and(|o| !o.running && o.notifications == 1)
    });
"""
assert t.count(a)==1
t=t.replace(a,"""    let began = std::time::Instant::now();
    let mut seen = String::new();
    wait(|| {
        let now = handle.last().map(|o| format!("running {} executing {} pending {} ready {} notifications {} events {} revision {:?} loss {:?} latest {:?}", o.running, o.executing, o.pending, o.ready, o.notifications, o.events, o.revision, o.last_loss, o.latest)).unwrap_or_else(|_| "none".into());
        if now != seen { eprintln!("PROBE {} ms {now}", began.elapsed().as_millis()); seen = now; }
        handle
            .last()
            .is_ok_and(|o| !o.running && o.notifications == 1)
    });
""")
b="test('owed', {timeout: 15000}, async () => {\n"
assert t.count(b)==1
t=t.replace(b,b+"  const t0 = Date.now(); const say = (m) => { try { process.getBuiltinModule('node:fs').appendFileSync('/tmp/probe-test', `${Date.now() - t0} ms ${process.pid} ${m}\\n`); } catch {} }; say('start');\n  setTimeout(() => say(`2 s: go is ${existsSync(tmpdir() + '/go') ? 'there' : 'not there'}`), 2000).unref();\n")
c="    const gate = watch(dir, () => {\n"
assert t.count(c)==1
t=t.replace(c,"    const gate = watch(dir, (e, f) => {\n      say(`event ${e} ${f}`);\n")
open(p,"w").write(t)
