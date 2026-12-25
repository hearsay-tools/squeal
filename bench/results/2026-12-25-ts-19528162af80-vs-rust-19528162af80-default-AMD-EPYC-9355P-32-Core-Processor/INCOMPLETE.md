# Incomplete: Rust's leg of size-l was late on a crowded machine

19528162af, cell `size-l`, one pair, the second attempt at a third pair for the directory `…-default-AMD-EPYC-3`. Stable's leg passed. In Rust's leg the edit that reaches every test (step 23) had no verdict after 300 s: 1,004 of 2,000 test files had their result, 200 were running and the others were waiting. The harness then found a result missing for that reason. No result was wrong and no message was missed.

Other tenants took 22.9 % of the sandbox's processor time during Rust's leg and 7.7 % during stable's (`steal` in `run.log`). In the complete `size-l` legs it was at most 0.9 %. The whole Rust leg was slow: half of its ordinary edits took more than 2.87 s, against 1.62 to 1.67 s in the complete legs, and that edit takes 151 to 184 s there. So the likely cause is the machine; it was not proved with another run. Do not compare times from this directory.
