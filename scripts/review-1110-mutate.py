import sys
from pathlib import Path
kind=sys.argv[1]
p=Path('rust/crates/squeal-engine/src/assembly/early.rs')
s=p.read_text()
if kind=='fresh':
    s=s.replace('            && index.fresh(&self.ledger)\n','')
elif kind=='many':
    s=s.replace('let [path] = batch.paths.as_slice() else {','let Some(path) = batch.paths.first() else {')
elif kind=='settings':
    s=s.replace('                    && !self.keying.is_setting(&self.ledger, &file, index, path)\n','')
elif kind=='spares':
    q=Path('rust/crates/squeal-scheduler/src/early.rs')
    q.write_text(q.read_text().replace('                    && !self.spares(f, now)\n',''))
elif kind=='skip':
    q=Path('rust/crates/squeal-engine/src/assembly/writer.rs')
    text=q.read_text().replace('pub(super) fn stage(&mut self, batch: Batch, at: i64) -> io::Result<()> {','pub(super) fn stage(&mut self, batch: Batch, at: i64) -> io::Result<()> {\n        let before = self.flights.iter().filter(|f| f.cutting()).count();\n        self.cut_on_hint(&batch)?;\n        if self.flights.iter().filter(|f| f.cutting()).count() > before { return Ok(()); }')
    q.write_text(text)
else: raise ValueError(kind)
p.write_text(s)
