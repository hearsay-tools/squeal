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

LOG='let _ = std::fs::OpenOptions::new().append(true).create(true).open("/home/runner/probe.log").map(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));'
def ed(f,a,b):
    s=open(f).read(); assert s.count(a)==1,(f,a,s.count(a)); open(f,'w').write(s.replace(a,b))
E='rust/crates/squeal-engine/src/'
ed(E+'outcomes/mod.rs',"            files.push(out);\n        }\n        Ok(self.pending","""            let line = format!("P1300 seq={seq} {} {:?} cause={:?} grew={} why={:?}\\n", out.file.path, out.decision, out.cause, out.key != s.key, out.states.first().and_then(|s| s.summary.as_ref()).map(|t| format!("{t:?}").chars().take(300).collect::<String>()));
            """+LOG+"""
            files.push(out);
        }
        Ok(self.pending""")
ed(E+'assembly/learn.rs',"""                        self.keying.bound(ledger, &mut row, &f.run, inputs)?;
""","""                        self.keying.bound(ledger, &mut row, &f.run, inputs)?;
                        let names = |field: &str| -> Vec<String> { row[field].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()).unwrap_or_default() };
                        let all = [names("paths"), names("directories")].concat();
                        let random: Vec<_> = all.iter().filter(|p| p.contains("/.tmp/") || p.split(['/', '-']).any(|x| x.len() >= 6 && x.chars().any(|c| c.is_ascii_digit()) && x.chars().any(|c| c.is_ascii_alphabetic()))).take(12).collect();
                        let line = format!("P1301 seq={} {} paths={} folders={} random={random:?}\\n", f.sequence, row["testFile"]["path"].as_str().unwrap_or("?"), names("paths").len(), names("directories").len());
                        """+LOG+"""
""")
f=E+'assembly/writer.rs'
ed(f,"        self.seldom = Default::default();\n        self.cut_on_hint(batch)?;\n","""        self.seldom = Default::default();
        let line = format!("P1302 {} look state={} full={} hints={} flights={}\\n", self.worktree, match self.state { State::Ready => "Ready", State::Quiet => "Quiet", State::Dirty => "Dirty", State::Discover => "Discover", State::Fence => "Fence", State::Key => "Key", State::Publish => "Publish", #[allow(unreachable_patterns)] _ => "other" }, batch.reconcile, batch.paths.len(), self.flights.len());
        """+LOG+"""
        self.cut_on_hint(batch)?;
""")
