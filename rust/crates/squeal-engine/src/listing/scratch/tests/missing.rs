//! 032-1202: full comparisons must still find new ignored inputs. They need
//! not sort and open every name below a folder they just proved missing.
use super::*;
use crate::revision::{CANDIDATES, Content};

#[test]
fn a_gone_folder_answers_for_its_absent_descendants() -> io::Result<()> {
    let mut t = Tree::new("gone-extras", ".tmp/\n", &["src/file"]);
    let ids = (0..256)
        .map(|n| {
            t.ledger
                .intern(format!("src/.tmp/{n}/pkg/src/index.ts").as_bytes())
        })
        .collect::<io::Result<Vec<_>>>()?;
    t.listing.set_extras(&ids);
    let batch = Batch {
        paths: vec![],
        reconcile: true,
        lost: None,
    };
    for i in 0..4 {
        let new = "src/.tmp/7/pkg/src/index.ts";
        if i == 2 {
            put(&t.root(), new);
        } else if i == 3 {
            fs::remove_dir_all(t.root().join("src/.tmp"))?;
        }
        CANDIDATES.set(0);
        let pass =
            t.listing
                .stage_attached(&mut t.ledger, &mut t.watch, &batch, 100, i64::MAX / 2)?;
        if i == 1 {
            assert_eq!(CANDIDATES.get(), 0);
        }
        let changes = pass.revision().changes();
        assert_eq!(changes.len(), usize::from(i >= 2));
        if i >= 2 {
            assert_eq!(changes[0].path, ids[7]);
            assert!(changes[0].ignored);
        }
        t.listing.accept(&mut t.ledger, pass)?;
        for (n, &id) in ids.iter().enumerate() {
            if i == 2 && n == 7 {
                assert!(matches!(t.ledger.hash(id), Content::Present(_)));
            } else {
                assert_eq!(t.ledger.hash(id), Content::Absent);
            }
        }
    }
    Ok(())
}
