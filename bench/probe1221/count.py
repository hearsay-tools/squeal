"""PROBE BRANCH ONLY (032-1221): name why each list row is written. count.py <rows.rs>"""
import sys
p = sys.argv[1]; s = open(p).read()
def r(a, b):
    global s
    assert s.count(a) == 1, (a, s.count(a)); s = s.replace(a, b)
r("    owner: Statement<'a>,\n", "    owner: Statement<'a>,\n    probe: Probe<'a>,\n")
r("            inventory,\n            lists:", "            inventory,\n            probe: Probe::new(tx, inventory)?,\n            lists:")
r("        if !(same && self.lists.claim(file)?) {", "        self.probe.why(file, row, same, old, &shared)?;\n        if !(same && self.lists.claim(file)?) {")
if "if self.leaves(file, row, shared.walk.as_ref())? {" in s:
    r("if self.leaves(file, row, shared.walk.as_ref())? {", "if self.leaves(file, row, shared.walk.as_ref())? {\n            self.probe.add(\"left at another key\");")
r("        if old == Some(&shared) {\n", "        if old == Some(&shared) {\n            self.probe.add(\"own already\");\n")
i = s.index(".exists([by.as_ref(), &file.project, &file.path, &walk.key])?"); j = s.index("{\n", i) + 2
s = s[:j] + '            self.probe.add("left at the same key");\n' + s[j:]
s += '''
struct Probe<'a> {
    row: Statement<'a>,
    n: std::collections::BTreeMap<String, usize>,
    me: String,
}
impl<'a> Probe<'a> {
    fn new(tx: &'a Transaction<'_>, inv: &Inventory) -> Result<Self> {
        let row = tx.prepare(
            "SELECT t.updated_by=?1,k.key,w.key IS ?4 FROM test_files t
             LEFT JOIN test_file_keys k ON k.worktree_id=t.updated_by AND k.project=t.project AND k.path=t.path
             LEFT JOIN test_file_list_walks w ON w.project=t.project AND w.path=t.path
             WHERE t.project=?2 AND t.path=?3",
        )?;
        Ok(Self { row, n: Default::default(), me: inv.worktree.clone() })
    }
    fn add(&mut self, what: &str) {
        *self.n.entry(what.into()).or_default() += 1;
    }
    fn why(&mut self, file: &TestFileRef, row: &File, same: bool, old: Option<&Shared>, new: &Shared) -> Result<()> {
        use rusqlite::OptionalExtension;
        let args = rusqlite::params![self.me, file.project, file.path, row.key];
        let got = self.row.query_row(args, |r| {
            Ok((r.get::<_, bool>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, bool>(2)?))
        });
        let who = match got.optional()? {
            None => "no row".to_owned(),
            Some((true, ..)) => "own row".into(),
            Some((_, None, bound)) => format!("writer without a key, bound to mine {bound}"),
            Some((_, key, bound)) if key == row.key => format!("writer at my key, bound {bound} walk same {}", old.is_some_and(|o| o.walk == new.walk)),
            Some((_, Some(_), bound)) => format!("writer at another key, bound to mine {bound}"),
        };
        let mine = if row.key.is_none() { ", I have no key" } else { "" };
        self.add(&format!("{} {who}{mine}", if same { "CLAIM" } else { "TEXT" }));
        Ok(())
    }
}
impl Drop for Probe<'_> {
    fn drop(&mut self) {
        use std::io::Write;
        let end = self.n.keys().any(|k| !k.starts_with("ahead"));
        if end && let Ok(mut f) = std::fs::OpenOptions::new().append(true).open("/home/runner/probe.log") {
            let _ = writeln!(f, "ROWS {} {:?}", &self.me[..6.min(self.me.len())], self.n);
        }
    }
}
'''
open(p, 'w').write(s)
