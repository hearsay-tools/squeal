//! The bytecode that stays from one pytest run in a container to the next.
use super::*;
use std::{os::unix::fs::MetadataExt, path::Path};

fn pyc(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            pyc(&entry.path(), found);
        } else if entry.path().extension().is_some_and(|e| e == "pyc") {
            found.push(entry.path());
        }
    }
}
/// The bytecode kept for the next run.
fn kept(t: &Scratch) -> Vec<PathBuf> {
    let mut found = vec![];
    for run in fs::read_dir(t.0.join("tmp")).unwrap() {
        pyc(&run.unwrap().path().join("cache/bytecode/abcd"), &mut found);
    }
    found
}

/// Python takes a `.pyc` by the size and the second of its source.
#[test]
fn an_edit_within_a_second_and_of_the_same_size_never_runs_old_bytecode() {
    let t = Scratch::new("kept-bytecode");
    let reg = fixture(&t);
    allow(&t, true);
    let module = t.0.join("repo/app.py");
    let write = |value: &str| {
        fs::write(&module, format!("V = {value}\n")).unwrap();
        let second = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        fs::File::options()
            .append(true)
            .open(&module)
            .unwrap()
            .set_modified(second)
            .unwrap();
    };
    write("1");
    t.write(
        "test_sample.py",
        "import app\ndef test_sample(): assert app.V == 1\n",
    );
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    for (now, value, expected) in [(0, "1", Outcome::Pass), (1, "2", Outcome::Fail)] {
        write(value);
        e.reconcile();
        let ran = result(&mut e, now);
        assert_eq!(ran.files[0].states[0].outcome, expected, "{ran:?}");
    }
    // The interpreter's own modules are kept. The venv here lies on the mount.
    let kept = kept(&t);
    let on_mount = t.0.canonicalize().unwrap().join("repo");
    let on_mount = on_mount.to_str().unwrap();
    // Python of Homebrew has a link among its own modules, so none are kept.
    assert!(!kept.is_empty() || cfg!(target_os = "macos"));
    assert!(
        kept.iter().all(|p| !p.to_str().unwrap().contains(on_mount)),
        "{kept:?}"
    );
    e.shutdown().unwrap();
}

/// The functions of `start.py`, without the start itself.
fn start_with(end: &str) -> Command {
    let start = include_str!("../../../src/assembly/host/container/start.py");
    let (functions, _) = start.split_once("\nroot = os.getcwd()").unwrap();
    let mut python = Command::new("python3");
    python
        .args(["-I", "-S", "-c"])
        .arg(format!("import json,os,site,sys\n{functions}\n{end}"));
    python
}
fn said(python: &mut Command) -> String {
    let out = python.output().unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// What `start.py` keeps of a folder of packages in the image.
#[test]
fn packages_that_lead_to_the_mount_keep_no_bytecode() {
    let t = Scratch::new("kept-links");
    let (mount, image) = (t.0.join("mount"), t.0.join("image"));
    fs::create_dir_all(mount.join("pkg")).unwrap();
    fs::write(mount.join("pkg/x.py"), "").unwrap();
    let own = |name: &str, link: &dyn Fn(&Path)| {
        let folder = image.join(name);
        fs::create_dir_all(folder.join("real/deep")).unwrap();
        link(&folder);
        let mut python = start_with("print(own(*sys.argv[1:]))");
        said(python.args([&folder, &mount])) == "True"
    };
    use std::os::unix::fs::symlink;
    assert!(own("plain", &|_| ()));
    assert!(own("inside", &|f| symlink("deep", f.join("real/alias"))
        .unwrap()));
    let pkg = mount.join("pkg");
    assert!(!own("folder", &|f| symlink(&pkg, f.join("pkg")).unwrap()));
    assert!(!own("deep", &|f| symlink(&pkg, f.join("real/deep/pkg")).unwrap()));
    assert!(!own("file", &|f| symlink(pkg.join("x.py"), f.join("x.py"))
        .unwrap()));
    // A folder elsewhere can lead to the mount in turn.
    let other = t.0.join("other");
    fs::create_dir(&other).unwrap();
    assert!(!own("elsewhere", &|f| symlink(&other, f.join("o")).unwrap()));
    let there = mount.join("site");
    fs::create_dir(&there).unwrap();
    symlink(&there, image.join("itself")).unwrap();
    assert!(!own("itself", &|_| ()));
}

/// `pip install` in a running container can leave another module of the same
/// size and with the same time. Its old bytecode must not run.
#[test]
fn a_package_that_changes_in_the_container_never_runs_its_old_bytecode() {
    const RUN: &str = "\
import subprocess
python, (image, mount, work, n) = sys.executable, sys.argv[1:]
site.getsitepackages = lambda: [image + '/site']
sys.base_prefix, sys.executable = image, image + '/bin/python'
bytecode(work + '/run' + n, work + '/kept', mount)
env = {**os.environ, 'PYTHONPYCACHEPREFIX': work + '/run' + n}
code = 'import sys; sys.path.insert(0, sys.argv[1]); from pkg import m; print(m.V)'
subprocess.run([python, '-S', '-c', code, image + '/site'], env=env, check=True)
";
    use std::os::unix::fs::symlink;
    type Change<'a> = (&'a str, &'a dyn Fn(&Path));
    let changes: [Change; 4] = [
        ("written", &|site| module(&site.join("pkg"), "2")),
        ("moved", &|site| {
            fs::rename(site.join("pkg"), site.join("old")).unwrap();
            fs::rename(site.join("../other"), site.join("pkg")).unwrap();
        }),
        ("linked", &|site| {
            fs::rename(site.join("pkg"), site.join("old")).unwrap();
            symlink(site.join("../other"), site.join("pkg")).unwrap();
        }),
        ("file", &|site| {
            fs::remove_file(site.join("pkg/m.py")).unwrap();
            symlink("../../other/m.py", site.join("pkg/m.py")).unwrap();
        }),
    ];
    for (name, change) in changes {
        let t = Scratch::new("kept-package");
        let image = t.0.canonicalize().unwrap().join("image");
        for (folder, value) in [("site/pkg", "1"), ("other", "2")] {
            fs::create_dir_all(image.join(folder)).unwrap();
            fs::write(image.join(folder).join("__init__.py"), "").unwrap();
            module(&image.join(folder), value);
        }
        let run = |n: &str| {
            // Later than the last change by more than one tick of the kernel.
            std::thread::sleep(Duration::from_millis(20));
            let (mount, work) = (t.0.join("repo"), t.0.join("work"));
            let mut python = start_with(RUN);
            python.args([&image, &mount, &work]).arg(n);
            let mut found = vec![];
            let value = said(&mut python);
            let known = fs::read_to_string(work.join("kept/known.json")).unwrap();
            let known = squeal_json::parse(&known).unwrap();
            pyc(
                &work.join("kept").join(known[2].as_str().unwrap()),
                &mut found,
            );
            let mut made = found
                .iter()
                .map(|p| (p.clone(), p.metadata().unwrap().ino()));
            (
                value,
                made.find(|(p, _)| p.to_str().unwrap().contains("/m.")),
            )
        };
        let first = run("1");
        assert_eq!(first.0, "1", "{name}");
        assert!(first.1.is_some(), "{name}");
        assert_eq!(run("2"), first, "{name}: kept while nothing changes");
        change(&image.join("site"));
        let third = run("3");
        assert_eq!(third.0, "2", "{name}");
        // A run that began before the change can still use it.
        assert!(first.1.as_ref().unwrap().0.exists(), "{name}");
        let fourth = run("4");
        assert_eq!(fourth.0, "2", "{name}");
        // Behind a link each folder counts, also one that others write in.
        if matches!(name, "written" | "moved") {
            assert_eq!(fourth, third, "{name}: kept again");
        }
    }
}
/// Always of the same size and with the same time.
fn module(folder: &Path, value: &str) {
    let file = folder.join("m.py");
    fs::write(&file, format!("V = {value}\n")).unwrap();
    let second = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let file = fs::File::options().append(true).open(&file).unwrap();
    file.set_modified(second).unwrap();
}

/// Batches of one run start at once.
#[test]
fn starts_beside_each_other_all_find_their_bytecode_folder() {
    const RUN: &str = "\
image, mount, work = sys.argv[1:]
site.getsitepackages = lambda: [image + '/site']
sys.base_prefix, sys.executable = image, image + '/bin/python'
children = []
for n in range(8):
    if not (child := os.fork()):
        prefix = work + '/run' + str(n)
        bytecode(prefix, work + '/kept', mount)
        os._exit(not os.path.isdir(prefix + image + '/site'))
    children.append(child)
print(sum(os.waitpid(c, 0)[1] for c in children))
";
    let t = Scratch::new("kept-beside");
    let image = t.0.canonicalize().unwrap().join("image");
    let folder = image.join("site/pkg");
    fs::create_dir_all(&folder).unwrap();
    module(&folder, "1");
    std::thread::sleep(Duration::from_millis(20));
    let work = t.0.join("work");
    for _ in 0..3 {
        let mut python = start_with(RUN);
        python.args([&image, &t.0.join("repo"), &work]);
        assert_eq!(said(&mut python), "0");
        for n in 0..8 {
            fs::remove_dir_all(work.join(format!("run{n}"))).unwrap();
        }
    }
}
