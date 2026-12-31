"""PROBE ONLY (032-1264): a line whenever an engine's own word on its readiness changes."""
f='rust/crates/squeal-engine/src/assembly/status.rs'; s=open(f).read()
a="    pub fn control(&self) -> Control<'_> {\n"; assert s.count(a)==1
s=s.replace(a,"""    pub fn control(&self) -> Control<'_> {
        thread_local!(static LAST: std::cell::Cell<Option<(bool, Standing, Standing, bool, bool, bool)>> = const { std::cell::Cell::new(None) });
        let c = self.said_control();
        let now = (c.ready, c.standing, c.first, c.no_edit, c.settling, c.executing);
        if LAST.replace(Some(now)) != Some(now) {
            let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
            let line = format!("P1264 {at} {} ready={} standing={:?} first={:?} no_edit={} settling={} executing={} problem={}\\n", self.worktree, now.0, now.1, now.2, now.3, now.4, now.5, c.problem.is_some());
            let _ = std::fs::OpenOptions::new().append(true).create(true).open("/home/runner/probe.log").map(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
        }
        c
    }
    fn said_control(&self) -> Control<'_> {
""")
open(f,'w').write(s)
