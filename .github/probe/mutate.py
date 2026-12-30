"""Test-only mutants of 032-1199 part c: the hunt must fail on them."""
import sys, pathlib
kind = sys.argv[1]
w = pathlib.Path('rust/crates/squeal-engine/src/assembly/writer.rs')
v = pathlib.Path('rust/crates/squeal-engine/src/listing/views.rs')
def sub(p, old, new):
    t = p.read_text(); assert t.count(old) == 1, (p, t.count(old)); p.write_text(t.replace(old, new))
if kind == 'readers':   # the readers of the listing keep their results
    sub(w, "let mut files: HashSet<_> = impact.affected.iter().cloned().collect();",
        "let mut files: HashSet<_> = impact.affected.iter().filter(|f| !impact.listing_readers.contains(f)).cloned().collect();")
elif kind == 'one':     # one reader of the listing is forgotten
    sub(w, "let mut files: HashSet<_> = impact.affected.iter().cloned().collect();",
        "let mut files: HashSet<_> = impact.affected.iter().filter(|f| impact.listing_readers.last() != Some(f)).cloned().collect();")
elif kind == 'guards':  # any folder, link or replacement counts as the known one, also two
    sub(w, "&& self.listing.same_folder(&self.ledger, pass, name)", "&& !name.is_empty()")
    sub(w, "            _ => false,\n        }\n    }\n\n    fn subset", "            _ => true,\n        }\n    }\n\n    fn subset")
else: sys.exit('unknown mutant')
