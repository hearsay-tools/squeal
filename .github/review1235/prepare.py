from pathlib import Path
import os
root=Path('rust/crates/squeal-daemon/src/test_news')
p=root/'budget.rs'
p.write_text(p.read_text()+'''\n#[cfg(test)]
impl Feed { pub(crate) fn review_revision(&self)->i64 {i64::from_le_bytes(self.bytes[self.bytes.len()-8..].try_into().unwrap())} }
''')
p=root/'parity/images.rs'
s=p.read_text().replace('match r.below(19) {','let op=r.below(19); eprintln!("OP {op}"); match op {')
p.write_text(s+Path(os.environ['TMPDIR'],'series.rs').read_text())
