//! 032-1209: a backlog in larger parts treats its bad files as one in parts of 16
//! does. Both run over the same files, and their small calls and strikes are compared.
use super::starts::{CONFIG, Tree, every};
use super::*;
use std::{collections::BTreeMap, time::Duration};

/// Ends by a signal for `*crash*`. With `../coy` it does not take its config, so
/// nothing is remembered and each later part asks which of its files are linted.
const TOOL: &str = r#"kind=lint
for a; do case $a in --print-config) kind=config ;; --debug) kind=debug ;; esac; done
while [ $# -gt 0 ] && [ "$1" != -- ]; do shift; done
[ $# -gt 0 ] && shift
[ -z "$SQUEAL_OXLINT_OBSERVE" ] || echo '{"reads":[],"unobserved":[],"started":null,"uncaught":null}' > "$SQUEAL_OXLINT_OBSERVE"
case $kind in
config) echo '{}'; [ ! -f ../coy ] || exit 3 ;;
debug)
    [ ! -f ../asked ] || case " $* " in *crash*) kill -9 $$ ;; esac
    [ ! -f ../coy ] || : > ../asked
    printf '%s\n' "$@" ;;
lint)
    case " $* " in *crash*) kill -9 $$ ;; esac
    echo "{\"number_of_files\":$#,\"diagnostics\":[]}" ;;
esac"#;

const BAD: [&str; 2] = ["crash", "hang"];

/// Files of one question, and whether the pass asked them as a larger part.
type Calls = Arc<Mutex<Vec<(bool, Vec<String>)>>>;
/// The real provider. It answers for `*hang*` at once and takes the time it is told.
struct Driven {
    ox: OxlintProvider,
    grow: bool,
    each: Duration,
    chance: Chance,
    trial: bool,
    lints: Calls,
    asks: Calls,
}
pub(super) struct Chance(pub u64);
impl Chance {
    pub fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }
}
impl LintProvider for Driven {
    fn use_lint_backend(&mut self, backend: Arc<dyn LintBackend>) {
        self.ox.use_lint_backend(backend);
    }
    fn open(&mut self, format: ObjectFormat) -> Result<LintDeclaration, LintOff> {
        self.ox.open(format)
    }
    fn refresh(&mut self, level: LintRefresh) -> Result<LintSnapshot, LintOff> {
        self.ox.refresh(level)
    }
    fn inputs(&mut self, paths: &[String]) -> Result<BTreeMap<String, LintFileInputs>, String> {
        (self.asks.lock().unwrap()).push((self.trial, paths.to_vec()));
        self.ox.inputs(paths)
    }
    fn verify_configs(&self, paths: &[&str]) -> Result<(), LintOff> {
        self.ox.verify_configs(paths)
    }
    fn lint(&mut self, files: &[LintFile]) -> Result<LintRunReport, LintOff> {
        let names: Vec<_> = files.iter().map(|f| f.path.clone()).collect();
        (self.lints.lock().unwrap()).push((self.trial, names.clone()));
        if self.grow {
            let noise = Duration::from_micros(self.chance.below(3000));
            std::thread::sleep(noise + self.each * files.len() as u32);
        }
        if names.iter().any(|name| name.contains("hang")) {
            let unknown = LintFileResult::Unknown {
                unknown: "timed out".into(),
                timed_out: true,
            };
            return Ok(LintRunReport {
                environment: self.ox.refresh(LintRefresh::None)?.environment,
                results: names.into_iter().map(|p| (p, unknown.clone())).collect(),
            });
        }
        self.ox.lint(files)
    }
    fn starts_anew(&self) -> Option<Duration> {
        self.ox.starts_anew().filter(|_| self.grow)
    }
    fn trial(&mut self, on: bool) {
        self.trial = on;
        self.ox.trial(on);
    }
    fn close(&mut self) {
        self.ox.close();
    }
}

struct Seen {
    lints: Vec<(bool, Vec<String>)>,
    asks: Vec<(bool, Vec<String>)>,
    states: Vec<LintKnownState>,
    off: Option<String>,
}
struct Case {
    names: Vec<String>,
    /// Asks for each part again, for the store remembers nothing.
    coy: bool,
    /// What one more file takes, in microseconds.
    each: u64,
    seed: u64,
}
impl Case {
    fn run(&self, grow: bool) -> Seen {
        let (lints, asks) = (Calls::default(), Calls::default());
        let mut t = Tree::of(self.names.clone(), TOOL, |ox| Driven {
            ox,
            grow,
            each: Duration::from_micros(self.each),
            chance: Chance(self.seed),
            trial: false,
            lints: lints.clone(),
            asks: asks.clone(),
        });
        if self.coy {
            fs::write(t.dir.path().join("coy"), "").unwrap();
        }
        let (revision, root) = (t.revision(1, &[CONFIG]), t.dir.path().join("repo"));
        let mut chance = Chance(!self.seed);
        let mut parts = 0;
        let report = loop {
            let report = t.pass.run_until(&revision, &every(), || {
                parts += 1;
                if parts == 1 {
                    for name in self.names.iter().filter(|name| name.contains("gone")) {
                        fs::remove_file(root.join(name)).unwrap();
                    }
                }
                // Only a pass after the first one asks for the files of a part again.
                if self.coy {
                    parts == 1
                } else {
                    grow && chance.below(6) == 0
                }
            });
            let report = report.unwrap();
            if !report.interrupted {
                break report;
            }
        };
        assert_eq!(report.failed, None);
        let states = t.db.lock().unwrap().states("w", Default::default());
        Seen {
            lints: lints.lock().unwrap().clone(),
            asks: asks.lock().unwrap().clone(),
            states: states.unwrap(),
            off: report.off,
        }
    }
}

fn bad<'a>(calls: &'a [(bool, Vec<String>)], trial: bool, kinds: &[&str]) -> Vec<&'a Vec<String>> {
    let spoiled = |name: &String| kinds.iter().any(|kind| name.contains(kind));
    let calls = calls.iter().filter(|(t, _)| *t == trial);
    calls
        .map(|(_, files)| files)
        .filter(|files| files.iter().any(spoiled))
        .collect()
}

#[test]
fn bad_files_cost_the_same_groups_and_strikes_as_without_growth() {
    let of = |files: usize, kinds: &[(usize, &'static str)]| -> Vec<String> {
        let kind = |i| kinds.iter().find(|(at, _)| *at == i).map_or("", |k| k.1);
        (0..files)
            .map(|i| format!("f{i:03}{}.js", kind(i)))
            .collect()
    };
    let mut cases = vec![];
    // Two bad groups. Cut at other places, their files spoil three.
    let two = of(300, &[(80, "crash"), (95, "crash"), (110, "crash")]);
    let shifted = [
        (100, "gone"),
        (104, "crash"),
        (105, "crash"),
        (121, "crash"),
    ];
    for each in [0, 100, 400] {
        for names in [two.clone(), of(300, &shifted)] {
            let (coy, seed) = (false, each);
            cases.push(Case {
                names,
                coy,
                each,
                seed,
            });
        }
    }
    for seed in 0..24 {
        let mut chance = Chance(seed);
        let files = 150 + chance.below(200) as usize;
        let near = chance.below(files as u64 - 60);
        let mut kinds = vec![];
        for (kind, most) in [("crash", 5), ("hang", 3)] {
            for _ in 0..chance.below(most) {
                let at = match chance.below(2) {
                    0 => near + chance.below(60),
                    _ => chance.below(files as u64),
                };
                kinds.push((at as usize, kind));
            }
        }
        let gone = [0, 2, 60][seed as usize % 3];
        kinds.extend((0..files).filter_map(|i| (chance.below(100) < gone).then_some((i, "gone"))));
        cases.push(Case {
            names: of(files, &kinds),
            coy: seed % 4 == 3,
            each: [0, 50, 200][chance.below(3) as usize],
            seed,
        });
    }
    let (mut answered, mut failed, mut few, mut unasked, mut off, mut on) = (0, 0, 0, 0, 0, 0);
    for (n, case) in cases.iter().enumerate() {
        let (plain, grown) = (case.run(false), case.run(true));
        assert_eq!(grown.off, plain.off, "case {n}");
        assert_eq!(grown.states, plain.states, "case {n}");
        assert!(plain.lints.iter().all(|(trial, _)| !trial));
        // What counts is asked in the very same groups, in the same order.
        assert_eq!(
            bad(&grown.lints, false, &BAD),
            bad(&plain.lints, false, &BAD),
            "case {n}"
        );
        let mut groups = plain.lints.iter();
        let single = grown.lints.iter().filter(|(trial, _)| !trial);
        for (_, files) in single {
            assert!(
                groups.any(|(_, group)| group == files),
                "case {n}: {files:?}"
            );
        }
        if case.coy {
            // One that hangs is asked for before, so only the others compare here.
            assert_eq!(
                bad(&grown.asks, false, &BAD[..1]),
                bad(&plain.asks, false, &BAD[..1]),
                "case {n}"
            );
            unasked += bad(&grown.asks, true, &BAD[..1]).len();
        }
        let spoiled = bad(&grown.lints, true, &BAD);
        failed += spoiled.len();
        few += spoiled.iter().filter(|files| files.len() <= 16).count();
        answered += grown.lints.iter().filter(|(trial, _)| *trial).count() - spoiled.len();
        match &plain.off {
            Some(_) => off += 1,
            None if bad(&plain.lints, false, &BAD).is_empty() => (),
            None => on += 1,
        }
    }
    let seen = [answered, failed, few, unasked, off, on];
    assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
}
