import pathlib, sys
fault = "fault" in sys.argv
E = pathlib.Path("rust/crates/squeal-engine/src")
def edit(name, old, new, front=True):
    p = E / name; s = p.read_text(); assert s.count(old) == 1, (name, old, s.count(old))
    p.write_text(s.replace(old, new + old if front else new))
at = lambda n: f'#[cfg(test)]\n        crate::probe::at("{n}");\n'
L = "listing/mod.rs"
edit(L, "        let mut rules = self.rules.clone();\n        rules.standing.retain", at("selected"))
edit(L, "        let top = self.look_top(", at("looked"))
edit(L, "        let mut source = Disk::listed(", at("confirmed"))
edit(L, "        let changed = revision.changes().iter()", at("verified"))
edit("keying/reads/build.rs", "            if !known {\n                unproved.insert(name);", '#[cfg(test)]\n            crate::probe::at(&format!("keys:{p}"));\n')
with (E / "lib.rs").open("a") as f: f.write('''
#[cfg(test)]
#[allow(dead_code)]
pub(crate) mod probe {
    use std::{cell::RefCell, collections::BTreeSet};
    type Hook = (String, Box<dyn FnOnce()>);
    thread_local! {
        static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
        static GONE: RefCell<BTreeSet<Vec<u8>>> = const { RefCell::new(BTreeSet::new()) };
    }
    pub fn reset() {
        HOOK.set(None);
        GONE.set(BTreeSet::new());
    }
    pub fn arm(at: &str, f: impl FnOnce() + 'static) {
        HOOK.set(Some((at.into(), Box::new(f))));
    }
    pub fn armed() -> bool {
        HOOK.with_borrow(Option::is_some)
    }
    pub fn at(name: &str) {
        let hook = HOOK.with_borrow_mut(|h| h.take_if(|(n, _)| n == name));
        if let Some((_, f)) = hook {
            f();
        }
    }
    pub fn gone(name: &[u8]) -> bool {
        GONE.with_borrow(|g| g.iter().any(|p| name.starts_with(p)))
    }
    pub fn remember(prefix: &[u8]) {
        GONE.with_borrow_mut(|g| g.insert(prefix.into()));
    }
}
''')
with (E / "keying/reads/differential.rs").open("a") as f: f.write("mod review1202;\n")
(E / "keying/reads/differential/review1202.rs").write_text(pathlib.Path("probe1202/review1202.rs").read_text())
if fault:
    edit("listing/missing.rs", "        if !self.recent.is_empty()\n", "        #[cfg(test)]\n        if crate::probe::gone(name.as_os_str().as_encoded_bytes()) {\n            return Ok(true);\n        }\n")
    edit("listing/missing.rs", "        self.gone.insert(prefix);", "        #[cfg(test)]\n        crate::probe::remember(&self.recent);\n")
D = pathlib.Path("rust/crates/squeal-daemon/tests/journal")
with (D / "growth.rs").open("a") as f: f.write("mod r1202;\n")
(D / "growth/r1202.rs").write_text(pathlib.Path("probe1202/restart.rs").read_text())
