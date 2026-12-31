//! 032-1307. The ledger keeps the digest of its rows. A restart computes it
//! from the stored rows, so a digest kept too long is a lost proof there.
use super::*;
use squeal_engine::revision::{FileStat, Source};
use std::{collections::HashMap, io};

#[derive(Clone, Default)]
struct Tree(HashMap<Vec<u8>, (f64, u64)>);
impl Source for Tree {
    fn stat(&mut self, path: &[u8]) -> io::Result<Option<FileStat>> {
        Ok(self.0.get(path).map(|&(mtime_ms, inode)| FileStat {
            mtime_ms,
            ctime_ms: 2.25,
            size: 120,
            inode,
        }))
    }
    fn hash(&mut self, path: &[u8]) -> io::Result<Option<String>> {
        // A touch or another inode alone keeps the content.
        Ok((self.0.get(path)).map(|&(at, _)| format!("h{}", (at / 3.0) as i64)))
    }
    fn now(&mut self) -> i64 {
        12345
    }
}

#[test]
fn a_long_sequence_of_passes_keeps_the_proof_of_a_restart() -> Result<()> {
    let mut db = database()?;
    let mut root = Root::new(&mut db, "/repo")?;
    let names = [&b"a"[..], b"b", b"dir/c", b"\xff", b"d"];
    let ids = names.map(|n| root.ledger.intern(n).unwrap());
    let mut tree = Tree::default();
    let mut dice = 0x9e37_79b9_7f4a_7c15_u64;
    let mut roll = |n: u64| {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        dice % n
    };
    for step in 0..400 {
        let name = names[roll(5) as usize].to_vec();
        match roll(6) {
            0 | 1 => drop(tree.0.insert(name, (roll(9) as f64, roll(2)))),
            2 => drop(tree.0.remove(&name)),
            // Nothing moved, and the pass still counts as one.
            _ => (),
        }
        let all = ids.map(Candidate::file).to_vec();
        let stage = root.ledger.stage(&mut tree, batch(all)).unwrap();
        root.pass(&mut db, stage)?;
        root.publish(&mut db, &names)?;
        let snap = root.snapshot(&mut db)?;
        assert_eq!(snap.exact, Some(root.exact(&names)), "step {step}");
        assert_eq!(snap.rows.len(), tree.0.len(), "step {step}");
    }
    Ok(())
}
