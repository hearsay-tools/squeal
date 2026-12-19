//! Run only the files for which a keyed result cannot answer. Repeated and conditioned sides are forced.
use super::{Checkout, Evidence, Proof, Results, Runner, Stop, TestFileRef, runner};
impl Checkout {
    fn verify(&self) -> Result<(), Stop> {
        for hidden in &self.hidden {
            if self.tree.join(hidden).try_exists()? || self.tree.join(hidden).is_symlink() {
                return Err(
                    format!("{hidden} reappeared; the condition is not known to hold").into(),
                );
            }
        }
        for path in super::command::names(
            &self.tree,
            self.end,
            &["diff", "--name-only", "-z", &self.expected, "--"],
        )? {
            if !self
                .hidden
                .iter()
                .any(|h| std::path::Path::new(&path).starts_with(h))
            {
                return Err(format!("{path} changed in the temporary checkout").into());
            }
        }
        Ok(())
    }
}
impl Proof<'_> {
    pub(super) fn execute(
        &self,
        runner: &mut Runner,
        f: &TestFileRef,
        control: bool,
        checkout: &Checkout,
    ) -> Evidence {
        let a = self.args;
        let c = match runner.closure(f) {
            Ok(c) => c,
            Err(e) => return e.evidence(),
        };
        if let Some(path) = checkout.absent.iter().find(|p| c.paths.contains(p)) {
            return Evidence::unknown(format!("imports {path}, absent at {}", &checkout.code[..9]));
        }
        if let Err(e) = checkout
            .verify()
            .and_then(|_| self.check_loads(checkout, &c.paths))
        {
            return e.evidence();
        }
        if a.repeat == 1
            && (control || !a.conditioned())
            && let Some(r) = runner.stored(self.root, &c, false)
        {
            return Stop::left(self.end).map_or_else(|e| e.evidence(), |_| r);
        }
        if Stop::left(self.end).is_err() {
            return Stop::Budget.evidence();
        }
        if !runner.prepare(&f.project, None, &mut Vec::new()) {
            if Stop::left(self.end).is_err() {
                return Stop::Budget.evidence();
            }
            return Evidence {
                end: "prepare",
                from: Some("run"),
                runs: 1,
                ..Evidence::default()
            };
        }
        let mut runs = 0;
        loop {
            let mut r = runner.run(f, false);
            runs += r.runs;
            r.runs = runs;
            if r.waiting || r.end == "timeout" {
                return r;
            }
            if let Err(e) = checkout.verify() {
                return Evidence {
                    runs,
                    from: Some("run"),
                    ..match e {
                        Stop::Budget => Evidence {
                            end: "timeout",
                            ..Evidence::default()
                        },
                        other => other.evidence(),
                    }
                };
            }
            if r.end != "pass" || runs >= a.repeat {
                return r;
            }
        }
    }
    pub(super) fn red(
        &self,
        kind: &str,
        refs: &[TestFileRef],
        control: bool,
    ) -> (Results, Option<i64>) {
        if refs.is_empty() {
            return (Results::new(), None);
        }
        let (tests, code) = if kind == "source" {
            (self.head, self.base)
        } else {
            (self.base, self.head)
        };
        let mut results = Results::new();
        let checkout = Checkout::make(
            self.root,
            code,
            tests,
            self.changed,
            self.args,
            (!control).then_some(self.conditions),
            self.end,
        );
        let side = checkout
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|c| runner::open(&c.tree, &c.vars, self.end, None).map(|r| (r, c)));
        match side {
            Err(e) => {
                for file in refs {
                    results.insert(file.clone(), e.evidence());
                }
            }
            Ok((runners, side)) => {
                for mut r in runners {
                    for f in refs
                        .iter()
                        .filter(|f| r.files.contains(f))
                        .cloned()
                        .collect::<Vec<_>>()
                    {
                        results.insert(f.clone(), self.execute(&mut r, &f, control, side));
                    }
                    r.close();
                }
            }
        }
        (results, checkout.ok().map(|c| c.ms))
    }
    pub(super) fn default_case(
        &self,
        path: &str,
        loads: &[String],
    ) -> Result<&'static str, String> {
        let loaded = self
            .changed
            .iter()
            .filter(|p| p.as_str() == path || loads.contains(p))
            .collect::<Vec<_>>();
        if loaded.iter().any(|p| !self.args.test_side(p)) {
            Ok("source")
        } else if !loaded.is_empty() {
            Ok("test")
        } else if self.args.source.iter().any(|p| self.changed.contains(p)) {
            Ok("source")
        } else if self
            .args
            .with
            .iter()
            .chain(&self.args.files)
            .any(|p| self.changed.contains(p))
        {
            Ok("test")
        } else {
            Err(format!(
                "{}..HEAD changes nothing {path} loads; give --case source or --case test",
                &self.base[..9]
            ))
        }
    }
}
