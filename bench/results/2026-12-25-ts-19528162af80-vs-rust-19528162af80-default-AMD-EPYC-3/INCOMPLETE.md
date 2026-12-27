# Incomplete: the third Rust leg of size-l had one late verdict

19528162af, cells `ref,size-l`, both backends from the same commit. The three `ref` pairs and two `size-l` pairs are complete. In `size-l@rust-r3` one harmless edit (step 10) had no verdict after 60 s: 17 of its 25 test files were still queued. Its files were done late, and the next edits waited behind them. Nothing was wrong or missed.

Cause: `squeal status --wait` asked the daemon once to run the queued files sooner. The daemon was busy at that moment and refused, and the command did not ask again. Row 032-635 repairs it. The runner stops at the first failed leg, so `size-l@ts-r3` did not run. Two attempts at a third pair (suffixes `-5` and `-9355P-32-Core-Processor`) failed on machines where other tenants took 13 to 23 % of the processor time. So `size-l` has two complete pairs.
