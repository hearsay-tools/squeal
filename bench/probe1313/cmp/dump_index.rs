//! PROBE (032-1313)
use super::*;
impl Index {
    pub(crate) fn dump(&self) -> String {
        use std::fmt::Write;
        let mut o = String::new();
        fn sorted<K: Ord + std::fmt::Debug, V: std::fmt::Debug>(it: impl Iterator<Item = (K, V)>) -> String {
            let mut all: Vec<_> = it.collect();
            all.sort_by(|a, b| a.0.cmp(&b.0));
            all.iter().map(|x| format!("  {x:?}\n")).collect()
        }
        writeln!(o, "epoch {} git {:?} head {:?} wants {:?}", self.epoch, self.git, self.head.text, self.wants.commit).unwrap();
        for (id, key) in &self.files { writeln!(o, "{id:?} {key:#?}").unwrap(); }
        write!(o, "readers\n{}directories\n{}", sorted(self.readers.iter()), sorted(self.directories.iter())).unwrap();
        writeln!(o, "tops {:?} heads {:?}", self.tops, self.heads).unwrap();
        write!(o, "shared\n{}beyond\n{}", sorted(self.shared.iter().map(|x| (x, ()))), sorted(self.beyond.iter().map(|x| (x, ())))).unwrap();
        let mut c: Vec<_> = self.conflicts.iter().map(|x| format!("{x:?}")).collect(); c.sort();
        writeln!(o, "conflicts {c:#?} notes {:?} unmatched {:?}", self.runtime_notes, self.unmatched).unwrap();
        let mut names: Vec<_> = self.projects.keys().collect(); names.sort();
        for n in names {
            let p = &self.projects[n];
            writeln!(o, "project {n} {} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}", p.environment.hash, p.environment.descriptor.files, p.walk_files, p.installed_inputs,
                p.optional, p.installed, p.outside, p.note, p.patches, p.roots, p.imports, p.patch_components, p.patch_subtrees).unwrap();
        }
        o
    }
}
