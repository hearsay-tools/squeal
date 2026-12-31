//! One changed fact per read of a memo saved by a whole listing.
use super::*;
use crate::keying::{
    FileKey, Plan,
    reads::{DiskInstall, Memo},
};
use squeal_json::{array, object};

fn refresh(
    keys: &mut Keying,
    ledger: &mut Ledger,
    listing: &mut Listing,
    watch: &mut Watch,
    read: &Observation<'_>,
) -> io::Result<Index> {
    for _ in 0..4 {
        let batch = Batch {
            paths: vec![],
            lost: None,
            reconcile: true,
        };
        let pass = listing.stage(ledger, watch, &batch, 100, 1000)?;
        listing.accept(ledger, pass)?;
        if let Some(index) = keys.refresh(ledger, listing, read)? {
            return Ok(index);
        }
    }
    panic!("registration did not settle")
}

#[test]
fn a_new_name_after_rule_reordering_meets_the_same_rules_as_on_a_cold_start() -> io::Result<()> {
    fixture("reorder", |root, listing, ledger, watch, read| {
        let mut keys = Keying::default();
        let file = &read.closures[0].test_file;
        for path in ["a", "b"] {
            fs::write(root.join(path), path)?;
        }
        let mut policy = read.policy.clone();
        policy.insert(
            "inputs",
            object! {"t*" => array!["a*"], "u*" => array!["b*"]},
        );
        let before = refresh(
            &mut keys,
            ledger,
            listing,
            watch,
            &Observation {
                policy: &policy,
                ..read
            },
        )?;
        assert_eq!(
            before.get(ledger, file).unwrap().closure_paths(ledger)?,
            ["a", "t"]
        );
        // A pure reorder can hide stale indices when both tables are warm.
        policy.insert(
            "inputs",
            object! {"u*" => array!["b*"], "t*" => array!["a*"]},
        );
        fs::write(root.join("a-new"), "new")?;
        let read = Observation {
            policy: &policy,
            ..read
        };
        let warm = refresh(&mut keys, ledger, listing, watch, &read)?;
        let cold = refresh(&mut Keying::default(), ledger, listing, watch, &read)?;
        let key = warm.get(ledger, file).unwrap();
        assert_eq!(key.closure_paths(ledger)?, ["a", "a-new", "t"]);
        assert_eq!(key, cold.get(ledger, file).unwrap());
        Ok(())
    })
}

#[test]
fn a_first_part_checks_every_input_even_when_the_ordinary_hashes_stand() -> io::Result<()> {
    fixture("guards", |root, listing, ledger, watch, read| {
        for path in ["a", "b", "alias", "shared"] {
            fs::write(root.join(path), "same")?;
        }
        fs::create_dir(root.join("dir"))?;
        fs::write(root.join("dir/item"), "file")?;
        let closure = Closure {
            test_file: read.closures[0].test_file.clone(),
            paths: ["a", "b", "dir/", "missing"].map(Arc::from).to_vec(),
            imports: None,
            globs: None,
            own_walk: true,
            packages: None,
        };
        let read = Observation {
            closures: &[closure],
            ..read
        };
        let mut keys = Keying::default();
        let mut index = refresh(&mut keys, ledger, listing, watch, &read)?;
        let mut project = index.projects.remove("app").unwrap();
        let source = DiskInstall::new(root)?;
        let alias = keys.names.add("alias")?;
        let shared = ledger.intern(b"shared")?;
        let mut saved = Memo::default();
        let mut baseline = None;
        for change in [
            "save",
            "same",
            "dependencies",
            "runtime",
            "partial",
            "refused",
            "missing",
            "alias",
            "declare",
            "swap",
            "shared",
            "installed",
            "equal bytes",
            "view",
            "save partial",
            "outside",
        ] {
            if change == "view" {
                // The digest of entry names stays equal. The kind digest must move.
                fs::remove_file(root.join("dir/item"))?;
                fs::create_dir(root.join("dir/item"))?;
                refresh(&mut keys, ledger, listing, watch, &read)?;
            }
            if change == "installed" {
                project.installed.push('x');
            }
            // Isolate each fact at the memo boundary. A change to the full
            // policy or install can invalidate several at once and hide a
            // missing comparison. The cold pass always starts with no rows.
            let mut compute = |memo: &mut Memo, whole: bool| -> io::Result<FileKey> {
                let mut plan = Plan::new(
                    ledger,
                    listing,
                    &read,
                    &mut keys.observed,
                    &mut keys.names,
                    &mut keys.selection,
                    &mut keys.modules,
                    memo,
                )?;
                let mut file = plan.projects.get_mut("app").unwrap().files.pop().unwrap();
                file.declared.push(keys.names.find("a").unwrap());
                file.walk = Some(vec![]);
                let mut dependencies = String::new();
                let mut extra = vec![];
                match change {
                    "dependencies" => dependencies = "new".into(),
                    "runtime" => {
                        file.runtime.insert("alias".into(), true);
                    }
                    "partial" => file.partial = true,
                    "refused" => file.refused.push(("../unknown".into(), false)),
                    "missing" => file.walk = Some(vec![keys.names.find("missing").unwrap()]),
                    "alias" => file.aliases.push(alias),
                    "declare" => file.declared.clear(),
                    "swap" => file.declared[0] = keys.names.find("b").unwrap(),
                    "shared" => extra.push(shared),
                    "equal bytes" => {
                        let b = keys.names.find("b").unwrap();
                        let at = file.paths.iter().position(|&n| n == b).unwrap();
                        file.paths[at] = alias;
                    }
                    "save partial" => file.partial = true,
                    "outside" => {
                        file.partial = true;
                        file.outside = Some("unread".into());
                    }
                    _ => (),
                }
                let inputs = Inputs {
                    ledger,
                    listing,
                    names: &keys.names,
                    facts: keys.names.each(),
                    git: Some(true),
                    head: Default::default(),
                    sides: None,
                    sums: &Default::default(),
                    beyond: Default::default(),
                };
                let mut next = Memo::default();
                let mut attempt = next.project(memo, &project, &extra, &inputs, whole)?;
                let result = inputs.cached_file(
                    &source,
                    file,
                    (&project, &extra),
                    dependencies,
                    &mut Default::default(),
                    Some(&mut attempt),
                )?;
                if whole {
                    *memo = next;
                }
                Ok(result)
            };
            let save = matches!(change, "save" | "save partial");
            let warm = compute(&mut saved, save)?;
            let cold = compute(&mut Memo::default(), true)?;
            if change == "installed" {
                project.installed.pop();
            }
            assert_eq!(warm, cold, "{change}");
            if save {
                baseline = Some(warm);
            } else {
                assert_eq!(
                    Some(&warm) == baseline.as_ref(),
                    change == "same",
                    "{change}"
                );
            }
        }
        Ok(())
    })
}

/// 032-1247: each copy was 6 MB with 2,550 tests, and a worktree had three.
#[test]
fn a_kept_key_and_the_next_index_share_one_list_of_inputs() -> io::Result<()> {
    fixture("one-list", |_, listing, ledger, watch, read| {
        let mut keys = Keying::default();
        let file = &read.closures[0].test_file;
        let mut lists = vec![];
        for _ in 0..2 {
            let index = refresh(&mut keys, ledger, listing, watch, &read)?;
            lists.push(index.get(ledger, file).unwrap().inputs.clone());
        }
        assert_eq!(keys.memo.hits, 1);
        assert!(!lists[0].is_empty() && Arc::ptr_eq(&lists[0], &lists[1]));
        Ok(())
    })
}
