//! 032-1186: a missing config name is no shared input. Neither a name
//! reported by a peer nor its first exact look alone proves that it is gone.
use super::*;
use squeal_engine::keying::GlobListings;
use squeal_json::{array, object};

const CONFIG: &str = ".hidden/new/vitest.config.mjs";
#[derive(Copy, Clone, PartialEq, Debug)]
enum Case {
    Missing,
    Present,
    Late,
    Error,
    Listed,
    Glob,
}

fn check(case: Case) {
    let repo = repo();
    let root = &repo.root;
    fs::write(root.join(".gitignore"), "node_modules/\n.hidden/\n").unwrap();
    fs::create_dir_all(root.join(".hidden/new")).unwrap();
    fs::write(root.join(".hidden/data"), "here").unwrap();
    let appear = || fs::write(root.join(CONFIG), "export default {};").unwrap();
    if case == Case::Present {
        appear();
    }
    let mut idle = Tree {
        repo: &repo,
        root,
        j: repo.start("idle"),
    };
    idle.current();
    if matches!(case, Case::Listed | Case::Glob) {
        let listing = object! {"observed"=>array![object!{
            "testFile"=>object!{"project"=>"app","path"=>"1.test.mjs"},
            "paths"=>array![], "directories"=>array![".hidden/new"]
        }]};
        let glob = GlobListings {
            project: "app".into(),
            module: "1.test.mjs".into(),
            listings: vec![".hidden/new/".into()],
        };
        let e = idle.j.engine_mut();
        if case == Case::Listed {
            assert!(e.merge_shared(Some(&listing), &[]).unwrap());
        } else {
            assert!(e.merge_shared(None, &[glob]).unwrap());
        }
        idle.current();
    }
    let growth = object! {"observed"=>array![object!{
        "testFile"=>object!{"project"=>"app","path"=>"x.test.mjs"},
        "paths"=>array![".hidden/data",CONFIG], "directories"=>array![]
    }]};
    assert!(
        idle.j
            .engine_mut()
            .merge_shared(Some(&growth), &[])
            .unwrap()
    );
    drive(
        &mut idle.j,
        |j| matches!(j.engine().pending(), Some((_, Write::Revision(stage))) if stage.updates().iter().any(|u| j.engine().ledger().paths().resolve(u.path) == Some(b".hidden/data"))),
    );
    if matches!(case, Case::Late | Case::Error) {
        let (_, still_absent) = idle.j.engine().pending_revocation().unwrap();
        assert!(still_absent());
        repo.rollback(&mut idle.j);
        if case == Case::Late {
            appear();
        } else {
            fs::rename(root.join(".hidden/new"), root.join(".hidden/old")).unwrap();
            std::os::unix::fs::symlink("new", root.join(".hidden/new")).unwrap();
        }
        assert!(!still_absent());
    }
    commit(&mut idle.j);
    if case == Case::Missing {
        assert_eq!(idle.without_key(), ["x.test.mjs"]);
        idle.current();
        appear();
        assert!(!idle.j.engine_mut().confirm_inputs(1001).unwrap());
        commit(&mut idle.j);
    }
    assert_eq!(idle.without_key().len(), FILES, "{case:?}");
    idle.proven();
    idle.j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_missing_here_but_not_there_then_a_real_config_appears() {
    check(Case::Present);
    check(Case::Missing);
}
#[test]
#[ignore = "requires paired Node executables"]
fn peer_absence_must_still_be_true_at_the_write() {
    check(Case::Late);
    check(Case::Error);
}
#[test]
#[ignore = "requires paired Node executables"]
fn peer_absence_under_a_listing_or_glob_is_not_private() {
    check(Case::Listed);
    check(Case::Glob);
}
