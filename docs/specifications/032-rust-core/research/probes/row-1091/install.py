"""Install the same independent probes into an exact base/head checkout."""
from pathlib import Path
import shutil
import sys

source, target = map(Path, sys.argv[1:])
shutil.copyfile(source / "gateway.rs", target / "rust/crates/squeal-remote/tests/review_1091.rs")
walk = target / "rust/crates/squeal-cli/tests/daemon/remote_walk"
shutil.copyfile(source / "client.rs", walk / "review_1091.rs")
with (walk / "mod.rs").open("a") as out:
    out.write("\nmod review_1091;\n")
