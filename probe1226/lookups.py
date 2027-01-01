"""PROBE BRANCH ONLY (032-1355). lookups.py <checkout>/rust/crates : counts the comparisons of every search in a squeal_json::Object, by caller."""
import sys
from pathlib import Path
R = Path(sys.argv[1]) / 'squeal-json/src'
def patch(name, *pairs):
    p = R / name; s = p.read_text()
    for old, new in pairs:
        assert s.count(old) == 1, (name, s.count(old), old)
        s = s.replace(old, new)
    p.write_text(s)
(R / 'tally.rs').write_text('''
use std::{collections::HashMap, fmt::Write, panic::Location, sync::{Mutex, Once}};
type Table = HashMap<(&'static Location<'static>, &'static str), [u64; 3]>;
static ALL: Mutex<Option<Table>> = Mutex::new(None);
static WRITER: Once = Once::new();
pub(crate) fn add(at: &'static Location<'static>, what: &'static str, steps: usize, len: usize) {
    if len < 64 {
        return;
    }
    WRITER.call_once(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let mut text = String::new();
            for ((at, what), [calls, steps, longest]) in ALL.lock().unwrap().iter().flatten() {
                let _ = writeln!(text, "{}:{} {what} {calls} {steps} {longest}", at.file(), at.line());
            }
            let path = format!("/home/runner/work/_temp/lookups-{}", std::process::id());
            let _ = std::fs::write(format!("{path}.new"), text).and_then(|()| std::fs::rename(format!("{path}.new"), path));
        });
    });
    let mut all = ALL.lock().unwrap();
    let sum = all.get_or_insert_default().entry((at, what)).or_default();
    *sum = [sum[0] + 1, sum[1] + steps as u64, sum[2].max(len as u64)];
}
''')
patch('lib.rs', ('mod string;\n', 'mod string;\nmod tally;\n'),
      ('    pub fn get(&self, key: &str) -> Option<&Value> {\n        self.as_object().and_then(|object| object.get(key))\n', '    #[track_caller]\n    pub fn get(&self, key: &str) -> Option<&Value> {\n        match self.as_object() {\n            Some(object) => object.get(key),\n            None => None,\n        }\n'),
      ('    fn index(&self, key: &str)', '    #[track_caller]\n    fn index(&self, key: &str)'))
patch('object.rs',
      ('    pub fn insert(&mut self', '    #[track_caller]\n    pub fn insert(&mut self'),
      ('        let value = value.into();\n', '        let value = value.into();\n        let found = self.entries.iter().position(|(k, _)| *k == key);\n        crate::tally::add(std::panic::Location::caller(), "insert", found.map_or(self.entries.len(), |at| at + 1), self.entries.len());\n'),
      ('    pub fn get(&self, key: &str) -> Option<&Value> {\n        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)\n', '    #[track_caller]\n    pub fn get(&self, key: &str) -> Option<&Value> {\n        let found = self.entries.iter().position(|(k, _)| k == key);\n        crate::tally::add(std::panic::Location::caller(), "get", found.map_or(self.entries.len(), |at| at + 1), self.entries.len());\n        found.map(|at| &self.entries[at].1)\n'))
