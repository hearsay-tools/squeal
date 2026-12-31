//! 032-1275. The lanes compare a machine with the Node that is here. A Node that
//! moves under a running daemon is taken over, without a stop and a start.
use super::*;

const TESTS: &str = r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"complexity":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#;
const NEXT: &str = "v22.99.0";

struct Bed {
    repo: Repo,
    path: std::ffi::OsString,
}

impl Bed {
    /// `bin/node` is the Node here. With `apart` the machine has its own.
    fn new(apart: bool, planning: &str, mode: &str) -> Self {
        let repo = Repo::new();
        seed(&repo.root, &repo.runtime);
        // It is right only on the Node from before.
        let text = format!(
            "import test from 'node:test';test('pass',()=>{{if(process.version==='{NEXT}')throw Error('other Node')}});"
        );
        fs::write(repo.root.join("x.test.mjs"), text).unwrap();
        commit(&repo, "x.test.mjs");
        fs::write(repo.root.join("squeal.config.json"), TESTS).unwrap();
        commit(&repo, "squeal.config.json");
        fs::create_dir(repo.runtime.join("bin")).unwrap();
        let path = configure(&repo.root, &repo.runtime, planning);
        let pools = repo.runtime.join(".config/squeal/pools.json");
        let text = fs::read_to_string(&pools).unwrap();
        let mode = format!("\"environmentMode\":\"{mode}\",");
        fs::write(&pools, text.replace("\"whenLost\":\"not-run\",", &mode)).unwrap();
        if apart {
            let ssh = repo.runtime.join("ssh");
            let own = real();
            let own = format!(
                "export HOME\nPATH=\"{}:$PATH\"",
                own.parent().unwrap().display()
            );
            let text = fs::read_to_string(&ssh).unwrap();
            fs::write(&ssh, text.replacen("export HOME", &own, 1)).unwrap();
        }
        let first = repo.runtime.join("bin/node");
        let path = squeal_worktree::path_first(&first, Some(&path)).unwrap();
        let bed = Self { repo, path };
        bed.point(None);
        bed
    }

    /// Another program each time, as a version manager leaves it.
    fn point(&self, says: Option<&str>) {
        let home = &self.repo.runtime;
        self.says(says);
        // Of the start, not of the file: the entry of a version manager.
        let text = format!(
            "#!/bin/sh\necho \"$HOME $*\" >> '{0}/starts'\n. '{0}/pick'\nexec '{1}' $load \"$@\"\n",
            home.display(),
            real().display(),
        );
        let next = home.join("bin/next");
        fs::write(&next, text).unwrap();
        fs::set_permissions(&next, fs::Permissions::from_mode(0o700)).unwrap();
        fs::rename(next, home.join("bin/node")).unwrap();
    }
    /// The same program starts another Node.
    fn says(&self, version: Option<&str>) {
        let load = version.map_or(String::new(), |version| {
            let file = self.repo.runtime.join(format!("{version}.cjs"));
            let text = format!("Object.defineProperty(process,'version',{{value:'{version}'}});");
            fs::write(&file, text).unwrap();
            format!("load='--require {}'\n", file.display())
        });
        self.pick(&load);
    }
    fn pick(&self, script: &str) {
        let next = self.repo.runtime.join("next");
        fs::write(&next, script).unwrap();
        fs::rename(next, self.repo.runtime.join("pick")).unwrap();
    }

    fn run(&self, args: &[&str]) -> (Option<i32>, String) {
        let mut cli = self.repo.cli();
        let out = cli.env("PATH", &self.path).args(args).output().unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap())
    }
    fn named(&self) -> (Option<i32>, String) {
        self.run(&["status", "--wait", "20000", "x.test.mjs"])
    }
    fn hook(&self, id: &str, name: &str, event: &str) -> String {
        let env = [("PATH", self.path.to_str().unwrap())];
        let out = (self.repo).hook_output("claude-code", id, name, event, &env);
        String::from_utf8(out.stdout).unwrap()
    }
    /// The runner hosts that started here, not on the machine.
    fn starts(&self) -> usize {
        let text = fs::read_to_string(self.repo.runtime.join("starts")).unwrap();
        let there = self.repo.runtime.join("there");
        let here = |line: &&str| !line.starts_with(there.to_str().unwrap());
        let host = |line: &&str| line.contains("runner-host");
        text.lines().filter(here).filter(host).count()
    }
}

fn real() -> std::path::PathBuf {
    let paths = std::env::var_os("PATH").unwrap();
    let mut nodes = std::env::split_paths(&paths).map(|dir| dir.join("node"));
    nodes.find(|path| path.is_file()).unwrap()
}

/// 26, another, 26: the machine goes with it. No answer stands from the Node
/// before, nobody has to stop the daemon, and the hosts start once for each move.
#[test]
fn a_node_that_moves_to_and_fro_beside_a_remote_is_taken_over() {
    let bed = Bed::new(false, "local", "remote-key");
    bed.hook("one", "session-start", "SessionStart");
    let (code, text) = bed.named();
    assert_eq!(code, Some(0), "{text}");
    let first = bed.starts();
    assert!(first > 0);
    for (says, right) in [(Some(NEXT), 1), (None, 0), (Some(NEXT), 1), (None, 0)] {
        let before = bed.starts();
        bed.point(says);
        let (code, text) = bed.named();
        assert_eq!(code, Some(right), "{says:?}: {text}");
        let (_, full) = bed.run(&["status", "--full"]);
        let start = bed.hook("two", "session-start", "SessionStart");
        let tool = bed.hook("one", "post-tool-batch", "PostToolBatch");
        assert!(!tool.contains("could not list"), "{tool}");
        for text in [text, full, start] {
            assert!(!text.contains("Node here is now"), "{text}");
            assert!(!text.contains("squeal stop"), "{text}");
        }
        std::thread::sleep(Duration::from_millis(1500));
        let more = bed.starts() - before;
        assert!(more <= first + 1, "{more} after {first}: {says:?}");
    }
}

/// The machine keeps the Node from before. Its pass is none of this Node: the
/// tests run here, and status says why.
#[test]
fn a_machine_that_keeps_the_node_from_before_is_left_with_its_reason() {
    for (planning, mode) in [
        ("local", "match-local"),
        ("local", "remote-key"),
        ("remote", "match-local"),
        ("remote", "remote-key"),
    ] {
        let bed = Bed::new(true, planning, mode);
        bed.hook("one", "session-start", "SessionStart");
        let (code, text) = bed.named();
        assert_eq!(code, Some(0), "{text}");
        bed.point(Some(NEXT));
        let (code, text) = bed.named();
        assert_eq!(code, Some(1), "{planning} {mode}: {text}");
        // The answer can come while the machine is still asked.
        let why = format!("on the remote, {NEXT} here");
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let (_, text) = bed.run(&["status"]);
            if text.contains("refused (") && text.contains(&why) {
                break;
            }
            assert!(Instant::now() < end, "{planning} {mode}: {text}");
            std::thread::sleep(Duration::from_millis(100));
        }
        bed.point(None);
        let (code, text) = bed.named();
        assert_eq!(code, Some(0), "{planning} {mode}: {text}");
    }
}

/// Nothing on disk says that the entry of a version manager starts another
/// Node. The next host does, once, and the listing goes on with that one.
#[test]
fn the_same_program_with_another_node_is_taken_over_when_a_host_starts() {
    let bed = Bed::new(false, "local", "remote-key");
    bed.hook("one", "session-start", "SessionStart");
    let (code, text) = bed.named();
    assert_eq!(code, Some(0), "{text}");
    for (turn, (says, right)) in [(Some(NEXT), 1), (None, 0)].into_iter().enumerate() {
        bed.says(says);
        // A changed config starts the hosts again.
        let before = bed.starts();
        let config = TESTS.replacen("app", &format!("app{turn}"), 1);
        fs::write(bed.repo.root.join("squeal.config.json"), config).unwrap();
        let (code, text) = bed.named();
        assert_eq!(code, Some(right), "{says:?}: {text}");
        assert!(bed.starts() - before <= 3, "{} {before}", bed.starts());
    }
}

/// Which Node a version manager's entry starts depends on the folder. The first
/// question is asked where the hosts start, or it gets the global version and
/// the first host has to correct it.
#[test]
fn the_first_question_gets_the_node_of_the_project() {
    let starts = |project: Option<&str>| {
        let bed = Bed::new(false, "local", "remote-key");
        bed.says(project);
        let pick = fs::read_to_string(bed.repo.runtime.join("pick")).unwrap();
        let root = bed.repo.root.display();
        bed.pick(&format!("case \"$PWD\" in '{root}'*) :\n{pick};; esac\n"));
        bed.hook("one", "session-start", "SessionStart");
        let (code, text) = bed.named();
        assert_eq!(code, Some(i32::from(project.is_some())), "{text}");
        bed.starts()
    };
    assert_eq!(starts(Some(NEXT)), starts(None));
}

/// Another one at each start never lists. It waits as any failure does.
#[test]
fn another_node_at_each_start_is_no_loop() {
    let bed = Bed::new(false, "local", "remote-key");
    bed.hook("one", "session-start", "SessionStart");
    assert_eq!(bed.named().0, Some(0));
    let home = bed.repo.runtime.display().to_string();
    // `wc` of macOS puts spaces before the number.
    let script = format!(
        "n=$(($(wc -l < '{home}/starts')))\necho \"Object.defineProperty(process,'version',{{value:'v22.$n.0'}});\" > '{home}'/$n.cjs\nload=\"--require {home}/$n.cjs\"\n"
    );
    bed.pick(&script);
    let before = bed.starts();
    let config = TESTS.replacen("app", "other", 1);
    fs::write(bed.repo.root.join("squeal.config.json"), config).unwrap();
    std::thread::sleep(Duration::from_secs(5));
    let more = bed.starts() - before;
    assert!((2..=6).contains(&more), "{more}");
    let (_, text) = bed.run(&["status"]);
    let why = "Node here is another one at each start";
    assert!(text.contains(why), "{text}");
    // As soon as it stays, a later try goes on with it.
    bed.says(None);
    let end = Instant::now() + Duration::from_secs(40);
    while bed.named().0 != Some(0) {
        assert!(Instant::now() < end, "{}", bed.named().1);
        std::thread::sleep(Duration::from_millis(200));
    }
}
