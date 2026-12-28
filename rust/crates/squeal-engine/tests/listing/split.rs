//! 032-1076: a look on several threads says what a look on one thread says.
use super::*;
use std::os::unix::fs::symlink;

const FOLDERS: usize = 1_300;

/// Enough folders and files for each part of a look to be split.
fn wide() -> Repo {
    let repo = Repo::new();
    repo.write(".gitignore", "*.gen\n");
    for n in 0..FOLDERS {
        repo.write(format!("src/{:02}/{n}/one.ts", n % 40), "1");
        repo.write(format!("src/{:02}/{n}/two.ts", n % 40), "2");
    }
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "clean"]);
    repo
}

fn engine(repo: &Repo, threads: usize) -> io::Result<Engine> {
    let mut e = repo.start(Ledger::default())?;
    e.listing.set_threads(threads);
    for n in 0..FOLDERS {
        e.listing
            .name(&mut e.ledger, &format!("src/{:02}/{n}/", n % 40))?;
    }
    let extra = ["src/03/3/late.gen", "src/03/3", "gone/away.ts"];
    let extra = extra.map(|name| e.ledger.intern(name.as_bytes()).unwrap());
    e.listing.set_extras(&extra);
    e.start()?;
    Ok(e)
}

/// What a full look finds, by name.
fn found(e: &mut Engine, now: u64) -> io::Result<(Vec<String>, Vec<String>)> {
    let pass = e.stage(&full(), now)?;
    let changes = pass.revision().changes().iter().map(|c| {
        let name = e.ledger.paths().resolve(c.path).unwrap();
        let name = String::from_utf8_lossy(name);
        format!("{name} {:?} {:?} {}", c.old_hash, c.new_hash, c.ignored)
    });
    let mut changes: Vec<_> = changes.collect();
    changes.sort();
    let moved = pass.moved().to_vec();
    e.apply(pass)?;
    Ok((changes, moved))
}

#[test]
fn a_look_on_several_threads_finds_the_same() -> io::Result<()> {
    let repo = wide();
    let mut looks = [engine(&repo, 1)?, engine(&repo, 4)?];
    type Step = (&'static str, usize, fn(&Path) -> io::Result<()>);
    let steps: [Step; 8] = [
        ("nothing", 0, |_| Ok(())),
        ("an edit", 1, |r| fs::write(r.join("src/05/5/one.ts"), "3")),
        ("a new file", 1, |r| {
            fs::write(r.join("src/06/6/new.ts"), "3")
        }),
        ("an ignored input", 1, |r| {
            fs::write(r.join("src/03/3/late.gen"), "3")
        }),
        ("a file that goes", 1, |r| {
            fs::remove_file(r.join("src/07/7/two.ts"))
        }),
        ("a folder that goes", 2, |r| {
            fs::remove_dir_all(r.join("src/08/8"))
        }),
        ("a link in the place of a folder", 2, |r| {
            fs::remove_dir_all(r.join("src/09/9"))?;
            symlink("../10/10", r.join("src/09/9"))
        }),
        ("a repository of its own", 2, |r| {
            fs::create_dir(r.join("src/11/11/.git"))
        }),
    ];
    for (now, (what, least, make)) in steps.into_iter().enumerate() {
        make(&repo.0)?;
        let [one, four] = &mut looks;
        let one = found(one, now as u64 + 1)?;
        assert_eq!(found(four, now as u64 + 1)?, one, "{what}");
        assert!(one.0.len() >= least, "{what}: {one:?}");
        assert_eq!(one.0.is_empty(), least == 0, "{what}: {one:?}");
    }
    Ok(())
}
