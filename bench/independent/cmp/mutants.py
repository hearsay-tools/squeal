import sys, pathlib
E = pathlib.Path(sys.argv[1])
def put(f, old, new):
    p = E / f; s = p.read_text(); assert s.count(old) == 1, (f, old, s.count(old)); p.write_text(s.replace(old, new))
(E/'lib.rs').write_text((E/'lib.rs').read_text() + '''
#[cfg(test)]
pub(crate) fn mutant(n: u32) -> bool { static M: std::sync::OnceLock<u32> = std::sync::OnceLock::new(); *M.get_or_init(|| std::env::var("C1313_FAULT").ok().and_then(|x| x.parse().ok()).unwrap_or(0)) == n }
''')
put('keying/reads/memo.rs', 'is_some_and(|(segment, entry)| *segment == fact.segment && *entry == fact.entry)', 'is_some_and(|(segment, entry)| crate::mutant(1) || *segment == fact.segment && *entry == fact.entry)')
put('keying/reads/memo.rs', 'self.imports(source, std::mem::take(&mut file.first), hashes)?;', 'if !crate::mutant(2) { self.imports(source, std::mem::take(&mut file.first), hashes)?; }')
put('keying/modules.rs', 'same.filter(|prior| Arc::ptr_eq(&prior[i], row))', 'same.filter(|prior| crate::mutant(3) && prior[i].path == row.path || Arc::ptr_eq(&prior[i], row))')
put('keying/plan.rs', '(instead.any(listing), linked.any())', '(instead.any(listing) && !crate::mutant(4), linked.any() && !crate::mutant(5))')
put('listing/leads.rs', 'dir.is_empty() || rest.is_some_and(|rest| rest.is_empty()', 'dir.is_empty() || rest.is_some_and(|rest| crate::mutant(6) || rest.is_empty()')
put('keying/reads.rs','if fact.entry == ClosurePath::Config {','if fact.entry == ClosurePath::Config && !crate::mutant(7) {')
put('keying/names.rs', 'let mut left = std::mem::take(bits);','let mut left = std::mem::take(bits); if crate::mutant(8) { left &= u64::MAX >> 1; }')
