#!/usr/bin/env python3
"""Install the throwaway fixtures in an isolated candidate checkout."""
import argparse
import shutil
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("checkout", type=Path)
args = parser.parse_args()
fixtures = Path(__file__).resolve().parent
boundary = args.checkout.resolve() / "rust/crates/squeal-daemon/tests/service/boundary"
parent = boundary / "reread.rs"
module = '\n#[path = "reread/row584.rs"]\nmod row584;\n'
if "mod row584;" not in parent.read_text():
    with parent.open("a") as stream:
        stream.write(module)
shutil.copyfile(fixtures / "completions.rs", boundary / "reread/row584.rs")
partial = boundary / "first_part.rs"
if partial.exists():
    name = "fn row584_partial_fix_waits_for_unrelated_listing()"
    if name not in partial.read_text():
        with partial.open("a") as stream:
            stream.write("\n" + (fixtures / "partial.rs").read_text())
    print("Installed both row 584 red fixtures.")
else:
    print("Installed the completion fixture; this base has no first-part listing.")
