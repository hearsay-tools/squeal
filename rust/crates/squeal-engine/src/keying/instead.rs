//! What an import of a file finds in place of it, once that is there (032-880).
//! `./two` finds `two.json`, until `two.js` comes. The runner's walk hears of a
//! new name in the worktree, but of none in a nested repository. So these names
//! are inputs there, held as absent.
//! A folder is loaded by the `main` of its `package.json`. A runner names the
//! file it got, but not the manifest, nor what `main` named in vain. So each
//! manifest above the file counts too, whether it is there or not.
//! A link of the project that leads to a file counts everywhere, not only in a
//! nested repository (032-1005). It can lead to another file later, and the
//! runner names only the one that it got.
use super::names::{Name, Names, normal};
use crate::{
    listing::{Inside, Leads, Listing, within},
    revision::Ledger,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io, iter,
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
    let mut names: Vec<_> = bases.iter().flat_map(|base| with_ends(base)).collect();
    // The mock that a runner takes for this module.
    names.push(format!("{dir}/__mocks__/{name}"));
    names.retain(|n| n != path);
    names
}

fn with_ends(base: &str) -> impl Iterator<Item = String> {
    ENDS.iter().map(move |end| format!("{base}.{end}"))
}

/// Each name that the entry of this manifest can stand for.
fn entries(dir: &str, manifest: &str) -> Vec<String> {
    let read = squeal_json::parse(manifest).ok();
    let mut names = vec![];
    for field in ["main", "module", "browser"] {
        let entry = read.as_ref().and_then(|m| m[field].as_str());
        // One that leads out of the project, or is its root, is no name here.
        let named = |e: &str| normal(format!("{dir}{e}").trim_end_matches('/')).ok();
        if let Some(entry) = entry.and_then(named) {
            names.extend(with_ends(&entry));
            names.extend(with_ends(&format!("{entry}/index")));
            names.push(entry);
        }
    }
    names
}

/// What a folder above a module has.
struct Above {
    manifest: Vec<Name>,
    links: Vec<Inside>,
}

/// What `Instead` has for one module.
struct Found {
    /// So many links that git tells of are the first ones.
    links: usize,
    names: Box<[Name]>,
}

/// For one plan.
pub(super) struct Instead<'a> {
    leads: &'a Leads,
    /// By name.
    files: Vec<Option<Found>>,
    /// A module has a link that git tells of.
    linked: bool,
    /// By the folder, with its `/`.
    above: BTreeMap<String, Above>,
}

impl<'a> Instead<'a> {
    pub fn new(leads: &'a Leads) -> Self {
        Self {
            leads,
            files: vec![],
            linked: false,
            above: BTreeMap::new(),
        }
    }
    /// False: `of` has nothing for any module, and there are no links.
    pub fn any(&self, listing: &Listing) -> bool {
        !self.leads.inside().is_empty() || listing.has_nested()
    }
    pub fn of(
        &mut self,
        ledger: &Ledger,
        listing: &Listing,
        table: &mut Names,
        module: Name,
    ) -> io::Result<&[Name]> {
        let leads = self.leads;
        if !self.any(listing) {
            return Ok(&[]);
        }
        let slot = module.slot();
        if self.files.len() <= slot {
            self.files.resize_with(slot + 1, || None);
        }
        if self.files[slot].is_none() {
            let path = table.text(module).to_owned();
            let mut names = vec![];
            for link in leading(leads.inside(), &path) {
                names.push(table.add(link)?);
            }
            let links = names.len();
            self.linked |= links > 0;
            if listing.nested(ledger, &path) {
                for name in instead(&path) {
                    names.push(table.add(&name)?);
                }
                let ends = path.match_indices('/').map(|(at, _)| at + 1);
                for dir in iter::once(0).chain(ends).map(|end| &path[..end]) {
                    if !self.above.contains_key(dir) {
                        let above = Above::new(leads, listing, table, dir)?;
                        self.above.insert(dir.into(), above);
                    }
                    let above = &self.above[dir];
                    names.extend(&above.manifest);
                    for link in leading(&above.links, &path) {
                        names.push(table.add(link)?);
                    }
                }
            }
            let names = names.into();
            self.files[slot] = Some(Found { links, names });
        }
        Ok(self.files[slot].as_ref().map_or(&[], |found| &found.names))
    }
}

impl Instead<'_> {
    /// The links that git tells of among what `of` gave for this module.
    pub fn links(&self, module: Name) -> &[Name] {
        let found = self.files.get(module.slot()).and_then(Option::as_ref);
        found.map_or(&[], |found| &found.names[..found.links])
    }
    /// False: `links` has none for any module so far.
    pub fn linked(&self) -> bool {
        self.linked
    }
}

/// The links that lead to this file, and those that lead to such a link.
fn leading<'l>(links: &'l [Inside], path: &str) -> BTreeSet<&'l str> {
    let mut found = BTreeSet::new();
    let mut next = vec![path];
    while let Some(path) = next.pop() {
        for (link, _) in links.iter().filter(|l| within(path, &l.1)) {
            if found.insert(link.as_str()) {
                next.push(link);
            }
        }
    }
    found
}

impl Above {
    fn new(leads: &Leads, listing: &Listing, table: &mut Names, dir: &str) -> io::Result<Self> {
        let path = format!("{dir}package.json");
        let mut manifest = vec![table.add(&path)?];
        let text = fs::read_to_string(listing.root().join(path));
        for name in entries(dir, &text.unwrap_or_default()) {
            manifest.push(table.add(&name)?);
        }
        let links = leads.beside(dir);
        Ok(Self { manifest, links })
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

#[test]
fn a_manifest_names_what_its_entry_can_stand_for() {
    let all = |text| entries("sub/lib/", text).join(" ");
    for none in ["", "[]", "{}", r#"{"main":1}"#, r#"{"main":"../../../x"}"#] {
        assert_eq!(all(none), "", "{none}");
    }
    for root in ["", ".", "./", "/", "a/..", "a/../"] {
        let manifest = format!(r#"{{"main":"{root}"}}"#);
        assert!(entries("", &manifest).is_empty(), "{root}");
    }
    assert!(all(r#"{"main":"./"}"#).ends_with(" sub/lib"));
    let one = all(r#"{"main":"./out/../one/"}"#);
    assert!(one.starts_with("sub/lib/one.mjs "), "{one}");
    assert!(one.ends_with(" sub/lib/one"), "{one}");
    assert!(one.contains(" sub/lib/one/index.js "), "{one}");
}
