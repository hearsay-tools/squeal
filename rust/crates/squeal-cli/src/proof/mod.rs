//! Standalone committed proof (023 D5). Never run the green file unless red counts.
mod args;
mod checkout;
mod report;
mod verdict;
use crate::{
    Io,
    code_gate::{
        changes, deadline, list, names,
        runner::{self, Evidence, Runner},
        text,
    },
};
use args::Args;
use checkout::{Checkout, Conditions};
use squeal_ci::git_names::git;
use squeal_json::{Value, object};
use squeal_store::repos::TestFileRef;
use std::{collections::HashMap, path::Path, time::Instant};
type Results = HashMap<TestFileRef, Evidence>;

pub fn run(words: &[String], io: &mut Io<'_>) -> u8 {
    let a = match Args::parse(words) {
        Ok(a) => a,
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal proof: {e}\n\n{}", crate::HELP);
            return 2;
        }
    };
    let json = a.json;
    match prove(a, io, words) {
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal proof: {e}");
            2
        }
        Ok((code, v)) => {
            let _ = writeln!(
                io.stdout,
                "{}",
                if json {
                    squeal_json::to_string_pretty(&v)
                } else {
                    report::format(&v)
                }
            );
            code
        }
    }
}
struct Proof<'a> {
    root: &'a Path,
    base: &'a str,
    head: &'a str,
    args: &'a Args,
    changed: &'a [String],
    conditions: &'a Conditions,
    end: Instant,
}
impl Proof<'_> {
    fn execute(&self, runner: &mut Runner, f: &TestFileRef, control: bool) -> Evidence {
        let a = self.args;
        let Some(c) = runner.closure(f) else {
            return Evidence::unknown("not keyed");
        };
        if a.repeat == 1
            && (control || !a.conditioned())
            && let Some(r) = runner.stored(self.root, &c, false)
        {
            return r;
        }
        let mut runs = 0;
        loop {
            let mut r = runner.run(f, false);
            runs += r.runs;
            r.runs = runs;
            if r.end != "pass" || runs >= a.repeat {
                return r;
            }
        }
    }
    fn red(&self, kind: &str, refs: &[TestFileRef], control: bool) -> (Results, Option<i64>) {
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
            .and_then(|c| runner::open(&c.tree, &c.vars, self.end, false));
        match side {
            Err(e) => {
                for file in refs {
                    results.insert(file.clone(), Evidence::unknown(&e));
                }
            }
            Ok(runners) => {
                for mut r in runners {
                    for f in refs
                        .iter()
                        .filter(|f| r.files.contains(f))
                        .cloned()
                        .collect::<Vec<_>>()
                    {
                        results.insert(f.clone(), self.execute(&mut r, &f, control));
                    }
                    r.close();
                }
            }
        }
        (results, checkout.ok().map(|c| c.ms))
    }
    fn default_case(&self, path: &str, loads: &[String]) -> Result<&'static str, String> {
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
fn prove(mut a: Args, io: &Io<'_>, words: &[String]) -> Result<(u8, Value), String> {
    let start = Instant::now();
    let end = deadline(a.timeout);
    let root = squeal_store::layout::find_worktree_root(&io.cwd)
        .ok_or_else(|| format!("{} is not inside a git worktree", io.cwd.display()))?;
    let commit = |name: &str| {
        git(
            &root,
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{name}^{{commit}}"),
            ],
        )
    };
    let base = commit(&a.base).map_err(|_| format!("\"{}\" names no commit here", a.base))?;
    let head = commit("HEAD").map_err(|_| "HEAD names no commit: commit the test first")?;
    a.locate(&root, &io.cwd)?;
    let changed = names(
        &root,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            &base,
            &head,
            "--",
        ],
    )?;
    let conditions = Conditions::new(io, &root, &a, [&base, &head], end)?;
    let proof = Proof {
        root: &root,
        head: &head,
        base: &base,
        args: &a,
        changed: &changed,
        conditions: &conditions,
        end,
    };
    let candidates = changed
        .iter()
        .filter(|p| !a.files.contains(p))
        .cloned()
        .collect::<Vec<_>>();
    let unsettled = candidates
        .iter()
        .filter(|p| !a.with.contains(p) && !a.source.contains(p))
        .cloned()
        .collect::<Vec<_>>();
    let checkout = Checkout::make(&root, &head, &head, &[], &a, Some(&conditions), end);
    let mut green = checkout
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|c| runner::open(&c.tree, &c.vars, end, false));
    let mut refs = vec![];
    let mut imports = HashMap::new();
    let mut proving = vec![];
    let mut stopped = Results::new();
    let mut kind = a.case.as_deref();
    let mut loads = vec![];
    for path in &a.files {
        let before = refs.len();
        for r in green.iter_mut().flatten() {
            for f in r.files.clone().into_iter().filter(|f| &f.path == path) {
                refs.push(f.clone());
                let Some(c) = r.closure(&f) else {
                    stopped.insert(f, Evidence::unknown("not keyed"));
                    continue;
                };
                loads.extend(c.paths.clone());
                if !changed.contains(path) {
                    let read = unsettled
                        .iter()
                        .filter(|p| c.paths.contains(p))
                        .cloned()
                        .collect::<Vec<_>>();
                    let sources = candidates
                        .iter()
                        .filter(|p| a.source.contains(p))
                        .cloned()
                        .collect::<Vec<_>>();
                    imports.insert(f.clone(),object!{"unsettled"=>&unsettled,"read"=>read,"sources"=>sources,"stopped"=>!unsettled.is_empty()});
                    if !unsettled.is_empty() {
                        stopped.insert(
                            f,
                            Evidence::unknown(format!(
                                "the test is unchanged since {}; changed files not named: {}",
                                &base[..9],
                                unsettled.join(", ")
                            )),
                        );
                        continue;
                    }
                }
                if a.case.is_none() {
                    let chosen = proof.default_case(path, &c.paths)?;
                    if kind.is_some_and(|k| k != chosen) {
                        return Err("the named files need different cases; give --case or prove them in separate calls".into());
                    }
                    kind = Some(chosen);
                }
                proving.push(f);
            }
        }
        if before == refs.len() {
            let f = TestFileRef::new("", path);
            refs.push(f.clone());
            stopped.insert(
                f,
                Evidence::unknown(
                    green
                        .as_ref()
                        .err()
                        .cloned()
                        .unwrap_or_else(|| format!("{path} is not listed at HEAD")),
                ),
            );
        }
    }
    let (mut red, red_ms) = proof.red(kind.unwrap_or_default(), &proving, false);
    red.extend(stopped);
    let decided = proving
        .iter()
        .filter(|f| red.get(f).is_some_and(|e| verdict::counts(e, &a)))
        .cloned()
        .collect::<Vec<_>>();
    let mut answers = Results::new();
    for mut runner in green.unwrap_or_default() {
        for f in &decided {
            if runner.files.contains(f) {
                answers.insert(f.clone(), proof.execute(&mut runner, f, false));
            }
        }
        runner.close()
    }
    let (control, control_ms) = proof.red(
        kind.unwrap_or_default(),
        if a.conditioned() { &decided } else { &[] },
        true,
    );
    let mut counts = [0i64; 5];
    let mut runs = 0;
    let mut files = vec![];
    let mut not_run = 0;
    for f in refs {
        let r = red
            .remove(&f)
            .unwrap_or_else(|| Evidence::unknown("not listed at the red side"));
        let g = answers.get(&f);
        let c = control.get(&f);
        runs += r.runs + g.map_or(0, |v| v.runs) + c.map_or(0, |v| v.runs);
        let (index, file) =
            verdict::file(&f, &a, &r, g, c, imports.remove(&f).unwrap_or(Value::Null));
        if file["reason"] == "budget" || file["control"]["reason"] == "not run (budget)" {
            not_run += 1i64
        }
        counts[index] += 1;
        files.push(file)
    }
    let code = if counts[2] + counts[4] > 0 {
        3
    } else if counts[1] + counts[3] > 0 {
        1
    } else {
        0
    };
    let sides = |tests: &str, code: &str| object! {"tests"=>tests,"code"=>code,"with"=>&a.with,"source"=>&a.source};
    let rerun = |flag: &str| {
        files
            .iter()
            .any(|f| f["changedImports"]["stopped"].as_bool() == Some(true))
            .then(|| {
                report::rerun(
                    words,
                    flag,
                    unsettled
                        .iter()
                        .map(|p| crate::code::relative(&io.cwd, &root, p))
                        .collect(),
                )
            })
    };
    let unused = |paths: &[String], known: &[String]| {
        paths
            .iter()
            .filter(|p| !known.contains(p))
            .cloned()
            .collect::<Vec<_>>()
    };
    let dirty = changes(&root, "HEAD")?;
    Ok((
        code,
        object! {"version"=>"squeal-proof/1","case"=>kind,"base"=>&base,"head"=>&head,
        "red"=>kind.map(|k|if k=="source"{sides(&head,&base)}else{sides(&base,&head)}),"green"=>sides(&head,&head),
        "withUnused"=>unused(&a.with,&loads),"sourceUnused"=>unused(&a.source,&candidates),"withRerun"=>rerun("--with"),"sourceRerun"=>rerun("--source"),
        "dirty"=>dirty,"timeoutSeconds"=>a.timeout,"usedMs"=>start.elapsed().as_millis() as i64,"runs"=>runs,
        "conditions"=>object!{"env"=>a.env.iter().map(|(k,v)|object!{"name"=>k,"value"=>v.as_deref()}).collect::<Vec<_>>(),"without"=>conditions.given,"homeKeep"=>&a.keep},
        "repeat"=>a.repeat,"redErrors"=>&a.red_errors,"notRun"=>not_run,"rerun"=>(not_run>0).then(||report::rerun(words,"--timeout",vec![((a.timeout.min(i32::MAX as i64)+29)/30*60).to_string()])),
        "checkoutMs"=>object!{"red"=>red_ms,"control"=>control_ms,"green"=>checkout.as_ref().map_or(0,|c|c.ms)},
        "counts"=>verdict::VERDICTS.into_iter().zip(counts).collect::<squeal_json::Object>(),"files"=>files},
    ))
}
