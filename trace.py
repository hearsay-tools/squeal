import sys
from pathlib import Path
T='''
fn probe_trace(root: &std::path::Path, what: &str) {
    use std::io::Write as _;
    let ns = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(root.join("../trace")) {
        let _ = f.write_all(format!("{what} {ns}\\n").as_bytes());
    }
}
'''
def sub(f,a,b):
 s=f.read_text();assert s.count(a)==1,(f,a,s.count(a));f.write_text(s.replace(a,b))
e=Path('rust/crates/squeal-engine/src/assembly/confirm.rs')
sub(e,'        let pass = self.observe(&batch, at);\n        if pass.is_err() {\n            self.deferred = Some(batch);','        probe_trace(self.reg.env.root().as_ref(), "scan0");\n        let pass = self.observe(&batch, at);\n        probe_trace(self.reg.env.root().as_ref(), "scan1");\n        if pass.is_err() {\n            self.deferred = Some(batch);')
e.write_text(e.read_text()+T)
c=Path('rust/crates/squeal-cli/src/status_wait/mod.rs')
sub(c,'        let call = pass.elapsed();\n','        let call = pass.elapsed();\n        probe_trace(&root, "seen");\n        if let Some(ms) = std::env::var("PROBE_PAUSE").ok().and_then(|v| v.parse().ok()) {\n            std::thread::sleep(Duration::from_millis(ms));\n        }\n')
sub(c,'        let looked = Instant::now();\n','        let looked = Instant::now();\n        probe_trace(&root, "last");\n')
s=c.read_text();m='#[cfg(test)]\nmod decision_tests;';assert m in s;c.write_text(s.replace(m,T+m))
s=c.read_text();m='        // Live phase pages carry the edit window.';assert s.count(m)==1
c.write_text(s.replace(m,'''        probe_trace(&root, "read");
        if let Some(ms) = std::env::var("PROBE_PAUSE2").ok().and_then(|v| v.parse().ok()) {
            std::thread::sleep(Duration::from_millis(ms));
        }
'''+m))
if 'fix' in sys.argv:
 sub(c,'        alone = by_name::proves(obs, &selected);\n','''        alone = by_name::proves(obs, &selected);
        if alone && std::env::var_os("PROBE_LOOK").is_some() {
            let again = live.as_ref().and_then(|l| l.look(true, &names, by).ok());
            alone = again.is_some_and(|a| {
                a["named"] == obs["named"] && a["revision"] == obs["revision"]
            });
        }
''')
