//! One table holds the hashes of all kept files (032-1247). It must speak of
//! the pass that made them, whatever passes and edits came in between.
use super::*;

#[test]
fn a_kept_key_is_never_one_of_other_bytes() -> io::Result<()> {
    fixture("segments", |root, listing, ledger, watch, read| {
        // `both` is an input of two files, `one` and `two` of one each.
        let closure = |path: &str, paths: &[&str]| Closure {
            test_file: TestFileRef::new("app", path),
            paths: paths.iter().map(|&p| p.into()).collect(),
            imports: None,
            globs: None,
            own_walk: true,
            packages: None,
        };
        let closures = [
            closure("t", &["both", "one"]),
            closure("u", &["both", "two"]),
        ];
        for path in ["u", "both", "one", "two"] {
            fs::write(root.join(path), "a")?;
        }
        let mut keys = Keying::default();
        let mut hits = vec![];
        // An edit, and how many files the pass after it lists.
        for (step, (edit, files)) in [
            (None, 2),
            (None, 2),
            (Some(("one", "b")), 2),
            // The bytes of an earlier pass, which the table must have lost.
            (Some(("one", "a")), 2),
            // A first part sees the edit. The whole listing must see it too.
            (Some(("both", "b")), 1),
            (None, 2),
            (Some(("two", "b")), 1),
            // Back before the whole listing: nothing moved for it.
            (Some(("two", "a")), 2),
            (None, 2),
        ]
        .into_iter()
        .enumerate()
        {
            if let Some((path, text)) = edit {
                fs::write(root.join(path), text)?;
            }
            let read = Observation {
                closures: &closures[..files],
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
                    let whole = files == 2;
                    if let Some(index) = keys.refresh_for(ledger, listing, &read, &mut [], whole)? {
                        return Ok(index);
                    }
                }
                panic!("registration did not settle")
            };
            let warm = refresh(&mut keys)?;
            let cold = refresh(&mut Keying::default())?;
            for Closure { test_file, .. } in &closures[..files] {
                let [warm, cold] = [&warm, &cold].map(|index| index.get(ledger, test_file));
                assert!(warm.is_some() && warm == cold, "step {step} {test_file:?}");
            }
            if files == 2 {
                hits.push(keys.memo.hits);
            }
        }
        assert_eq!(hits, [0, 2, 1, 1, 0, 2, 2]);
        Ok(())
    })
}
