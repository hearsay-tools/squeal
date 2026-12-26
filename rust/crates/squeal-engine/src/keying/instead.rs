//! What an import of a file finds in place of it, once that is there (032-880).
//! `./two` finds `two.json`, until `two.js` comes. The runner's walk hears of a
//! new name in the worktree, but of none in a nested repository. So these names
//! are inputs there, held as absent.
use super::names::{Name, Names};
use crate::{listing::Listing, revision::Ledger};
use std::{
    collections::{BTreeMap, btree_map::Entry},
    io,
};

const ENDS: [&str; 10] = [
    "mjs", "js", "mts", "ts", "jsx", "tsx", "json", "cjs", "cts", "node",
];

fn instead(path: &str) -> Vec<String> {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    let Some((stem, end)) = name.rsplit_once('.') else {
        return vec![];
    };
    if end == "py" {
        return vec![format!("{dir}/{stem}/__init__.py")];
    }
    if !ENDS.contains(&end) {
        return vec![];
    }
    let mut bases = vec![format!("{dir}/{stem}")];
    if stem == "index" {
        bases.push(dir.into());
    }
    let ends = |base: String| ENDS.map(|end| format!("{base}.{end}"));
    let mut names: Vec<_> = bases.iter().cloned().flat_map(ends).collect();
    // The mock that a runner takes for this module.
    names.push(format!("{dir}/__mocks__/{name}"));
    names.retain(|n| n != path);
    names
}

/// By the name of the file, for one plan.
#[derive(Default)]
pub(super) struct Instead(BTreeMap<Name, Vec<Name>>);

impl Instead {
    pub fn of(
        &mut self,
        ledger: &Ledger,
        listing: &Listing,
        table: &mut Names,
        module: Name,
    ) -> io::Result<&[Name]> {
        if !listing.has_nested() {
            return Ok(&[]);
        }
        if let Entry::Vacant(entry) = self.0.entry(module) {
            let path = table.text(module).to_owned();
            let mut names = vec![];
            if listing.nested(ledger, &path) {
                for name in instead(&path) {
                    names.push(table.add(&name)?);
                }
            }
            entry.insert(names);
        }
        Ok(&self.0[&module])
    }
}

#[test]
fn only_a_file_that_an_import_can_name_without_its_end_has_others() {
    let all = |path| instead(path).join(" ");
    assert_eq!(all("sub/a.css"), "");
    assert_eq!(all("sub/Makefile"), "");
    assert_eq!(all("sub/a.py"), "sub/a/__init__.py");
    let two = all("sub/two.json");
    assert!(two.starts_with("sub/two.mjs sub/two.js ") && two.ends_with(" sub/__mocks__/two.json"));
    // The folder `sub/two` can stand beside it, and is no file.
    assert!(
        !two.split(' ')
            .any(|n| n == "sub/two" || n == "sub/two.json")
    );
    let index = all("sub/dir/index.js");
    assert!(index.contains("sub/dir.js") && index.contains("sub/dir/index.json"));
}
