# Incomplete: the Rust stress leg failed on one late broad edit

Beta.46 (`96a927d469`), cells `load-50,stress`, both backends from the same commit. The three `load-50` pairs are complete. In `stress@rust-r1` the last broad edit (500 files in each of six worktrees) was not done after 300 s: 204 of 500 in every worktree, the rest honestly pending. All 42 breaks and fixes and 60 harmless edits were right, with every message told. The runner stops at the first failed cell, so stable's stress leg did not run.
