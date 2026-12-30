//! A first part between whole listings must not cost all the other walks.
use super::*;
use crate::keying::{Packed, reads::VIEWS};
use squeal_wire::runner::FileImports;

#[test]
fn a_first_part_leaves_the_other_walks_for_the_next_whole_listing() -> io::Result<()> {
    fixture("part", |root, listing, ledger, watch, read| {
        let mut keys = Keying::default();
        for path in ["u", "v"] {
            fs::write(root.join(path), "test")?;
        }
        let mut closures = ["t", "u", "v"].map(|path| Closure {
            test_file: TestFileRef::new("app", path),
            paths: vec![],
            imports: Some(vec![]),
            globs: None,
            own_walk: true,
            packages: None,
        });
        let mut prior = None;
        for step in 0..9 {
            let whole = step % 2 == 0;
            if step == 2 {
                // A peer grew t's observations while this listing was open.
                use squeal_json::{array, object};
                let row = object! {
                    "testFile" => object! {"project" => "app", "path" => "t"},
                    "paths" => array!["t"], "directories" => array![]
                };
                let report = object! {"observed" => array![row]};
                keys.merge_shared(ledger, |_| true, |_, _| false, Some(&report), &[])?;
            }
            if step == 4 {
                // v moved after the first part. Its imports are still the same.
                fs::write(root.join("v"), "changed")?;
            }
            if step == 6 {
                // Now only the graph changes.
                closures[2].imports = Some(vec![Arc::new(FileImports {
                    path: "v".into(),
                    sha1: squeal_keys::digest::sha1_hex(&[b"changed"]),
                    static_paths: vec!["t".into()],
                    dynamic: vec![],
                })]);
            }
            let mut env = read.environments[0].clone();
            if step >= 7 {
                // A new environment from the first part cannot validate the
                // omitted files left under the old environment.
                env.runner.runner_version = "4".into();
            }
            let observation = Observation {
                environments: &[env],
                closures: if whole { &closures } else { &closures[..1] },
                ..read
            };
            let mut refresh = |keys: &mut Keying| -> io::Result<Index> {
                for _ in 0..4 {
                    let batch = Batch {
                        paths: vec![],
                        lost: None,
                        reconcile: true,
                    };
                    let pass = listing.stage(ledger, watch, &batch, 100, 1000)?;
                    listing.accept(ledger, pass)?;
                    if let Some(index) =
                        keys.refresh_for(ledger, listing, &observation, &mut [], whole)?
                    {
                        return Ok(index);
                    }
                }
                panic!("registration did not settle")
            };
            VIEWS.set(0);
            let index = refresh(&mut keys)?;
            if !whole {
                continue;
            }
            let views = VIEWS.get();
            let mut cold = Keying::default();
            let fresh = refresh(&mut cold)?;
            let mut packs = 0;
            for closure in &closures {
                let file = &closure.test_file;
                let key = index.get(ledger, file).unwrap();
                assert_eq!(key, fresh.get(ledger, file).unwrap());
                key.pack.get(|| {
                    packs += 1;
                    Ok(Packed {
                        hash: String::new(),
                        bytes: Box::default(),
                    })
                })?;
                if file.path == "v" {
                    let previous = prior.replace((key.key.clone(), key.view.clone()));
                    if let Some((before, view)) = previous {
                        assert_eq!(before != key.key, matches!(step, 4 | 8));
                        assert_eq!(view != key.view, matches!(step, 4 | 8));
                    }
                }
            }
            let expected = match step {
                0 => (3, 3),
                2 => (0, 0),
                4 => (1, 0),
                6 => (1, 1),
                _ => (3, 0),
            };
            assert_eq!((views, packs), expected, "step {step}");
        }
        Ok(())
    })
}

#[test]
fn a_first_part_reads_the_whole_memo_before_the_edit_runs() -> io::Result<()> {
    use crate::keying::reads::sums::tests::{AHEAD, READ};
    fixture("warm", |root, listing, ledger, watch, read| {
        AHEAD.set(10_000.0);
        let mut keys = Keying::default();
        let mut closures = Vec::new();
        for n in 0..61 {
            let path = format!("test{n}");
            fs::write(root.join(&path), "test")?;
            closures.push(Closure {
                test_file: TestFileRef::new("app", &path),
                paths: vec!["t".into()],
                imports: Some(vec![Arc::new(FileImports {
                    path: path.into(),
                    sha1: squeal_keys::digest::sha1_hex(&[b"test"]),
                    static_paths: vec!["t".into()],
                    dynamic: vec![],
                })]),
                globs: None,
                own_walk: true,
                packages: None,
            });
        }
        let mut counts = vec![];
        for size in [1, 60] {
            for (whole, edit) in [(true, false), (false, false), (false, true)] {
                if edit {
                    fs::write(root.join("t"), format!("edit {size}"))?;
                }
                let selected = if whole {
                    &closures[..]
                } else {
                    &closures[..size]
                };
                let observation = Observation {
                    closures: selected,
                    ..read
                };
                VIEWS.set(0);
                READ.set(0);
                let mut packs = 0;
                let mut keyed = false;
                for _ in 0..4 {
                    let batch = Batch {
                        paths: vec![],
                        lost: None,
                        reconcile: true,
                    };
                    let pass = listing.stage(ledger, watch, &batch, 100, 1000)?;
                    listing.accept(ledger, pass)?;
                    if let Some(index) =
                        keys.refresh_for(ledger, listing, &observation, &mut [], whole)?
                    {
                        for (_, key) in index.rows() {
                            key.pack.get(|| {
                                packs += 1;
                                Ok(Packed {
                                    hash: String::new(),
                                    bytes: Box::default(),
                                })
                            })?;
                        }
                        keyed = true;
                        break;
                    }
                }
                assert!(keyed);
                if !whole {
                    counts.push((VIEWS.get(), packs, READ.get()));
                }
            }
        }
        assert_eq!(counts, [(0, 0, 0), (1, 0, 0), (0, 0, 0), (60, 0, 0)]);
        Ok(())
    })
}
