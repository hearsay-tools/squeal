# Incomplete: stable's leg of size-l was late on a crowded machine

19528162af, cell `size-l`, one pair, meant as the third pair of the directory with suffix `-3`. Stable's leg ran first and failed: the edit that reaches every test (step 23) had no verdict after 300 s. The harness then read the coverage lists before that run had ended (1,999 functions instead of 2,001). Nothing else in the leg failed.

Other tenants took 12.8 % of this sandbox's processor time during the leg (`steal` in `run.log`). In the complete `size-l` legs of `-3` it was 0.1 to 0.9 %, and stable needed 192 to 224 s for the same edit there. So the likely cause is the machine, not the code; it was not measured further. The runner stops at the first failed leg, so the Rust leg did not run. Do not compare times from this directory.
