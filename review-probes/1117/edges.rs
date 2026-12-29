//! Independent listing and install edge probes.
use super::*;
#[test]
fn review_listing_edges() -> io::Result<()> {
    use std::{fs::{File,FileTimes}, os::unix::fs::symlink};
    use crate::revision::Content;
    fixture("review-edges", |root, listing, ledger, watch, initial| {
        fs::write(root.join("a"), "one")?;
        let mut keys = Keying::default();
        let c = Closure {test_file: initial.closures[0].test_file.clone(),paths:vec!["a".into()],imports:Some(vec![]),globs:None,own_walk:true,packages:None};
        let read = Observation {closures: std::slice::from_ref(&c), ..initial};
        let mut hashes = vec![];
        for step in 0..7 {
            match step {
                1 => { let mtime=fs::metadata(root.join("a"))?.modified()?; fs::write(root.join("a"),"two")?; File::options().write(true).open(root.join("a"))?.set_times(FileTimes::new().set_modified(mtime))?; },
                2 => { fs::remove_file(root.join("a"))?; fs::create_dir(root.join("a"))?; },
                3 => { fs::remove_dir(root.join("a"))?; fs::write(root.join("target"),"linktarget")?; symlink("target",root.join("a"))?; },
                4 => { fs::remove_file(root.join("a"))?; },
                5 => { fs::write(root.join("a"),"returned")?; },
                6 => { keys=Keying::default(); },
                _ => {},
            }
            let warm = super::review::refresh(&mut keys,listing,ledger,watch,&read,true)?;
            let fresh = super::review::refresh(&mut Keying::default(),listing,ledger,watch,&read,true)?;
            let a=warm.get(ledger,&c.test_file).unwrap();
            assert_eq!(a,fresh.get(ledger,&c.test_file).unwrap(),"step={step}");
            if step==1 { assert_ne!(hashes.last(),Some(&a.key)); }
            hashes.push(a.key.clone());
            let id=ledger.paths().lookup(b"a").unwrap();
            if step==4 { assert_eq!(ledger.hash(id),Content::Absent); }
            eprintln!("ROW listing_edge step={step} equal=true");
        }
        Ok(())
    })
}
