#!/usr/bin/env python3
"""Install the row-584 header probe into a disposable checkout."""
import argparse
import shutil
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("checkout", type=Path)
parser.add_argument("--after-check", action="store_true", help="place the withdrawal after the final SQL check instead")
args = parser.parse_args()
source = Path(__file__).resolve().parent
crate = args.checkout.resolve() / "rust/crates/squeal-daemon"
parent = crate / "tests/service/boundary/live.rs"
module = '\n#[path = "row584_header.rs"]\nmod row584_header;\n'
if "mod row584_header;" not in parent.read_text():
    with parent.open("a") as stream:
        stream.write(module)
shutil.copyfile(source / "header.rs", crate / "tests/service/boundary/row584_header.rs")
parent = crate / "src/hook_read/mod.rs"
static = "\n#[cfg(test)]\nthread_local! { pub(crate) static REVIEW_AFTER_LOOK: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) }; }\n"
if "static REVIEW_AFTER_LOOK:" not in parent.read_text():
    with parent.open("a") as stream:
        stream.write(static)
parent = crate / "src/hook_read/guard.rs"
text = parent.read_text()
callback = "\n        #[cfg(test)] if let Some(run) = super::REVIEW_AFTER_LOOK.take() { run(); }\n"
if args.after_check:
    anchor = "        if Instant::now() >= g.end {\n            return Err(io::ErrorKind::TimedOut.into());\n        }\n        Ok(moved)"
    assert text.count(anchor) == 1
    text = text.replace(anchor, callback + anchor)
elif "let seen = g.look(owner, &told)?;" in text:
    anchor = "let seen = g.look(owner, &told)?;"
    text = text.replace(anchor, anchor + callback)
else:
    anchor = "        let valid = writer::snapshot(self.scratch, StoreKind::Main, |tx| {"
    assert text.count(anchor) == 1
    text = text.replace(anchor, callback + anchor)
parent.write_text(text)
