# Incomplete: the Rust stress leg did not finish its last broad edit

19528162af (beta.76 plus row 600), cells `load-50,stress`, both backends from the same commit. The three `load-50` pairs are complete. In `stress@rust-r1` the last broad edit (500 files in each of six worktrees) was not done after 300 s in any worktree: 296 to 496 of 500 honestly pending. All 48 breaks and fixes and 60 harmless edits were right and in time, with every message told. The runner stops at the first failed cell; stable's stress leg is in the directory with the suffix `-4`, and it did not finish this edit either.

Do not read the stress times against beta.46. Beta.46 ran the tests at normal priority. Since row 601 Rust runs them at the low priority (nice 10) that stable always used. Beside four busy processes that leaves both about 0.35 of a core, against 1.34 for beta.46.
