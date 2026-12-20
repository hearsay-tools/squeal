# Beta.5 follow-up: named wait and hooks (verification)

Use /worker. Compare TS `5ccbbc7cc1693f03f2c2b8980ee80a8a6ae0c5ef` with the
exact repaired Rust candidate in the dispatch via `bench/boat-run.sh --ref
<TS> --rust <candidate> --cells @hooks --steps 24 --repeat 3`, default
profile. Record the SHAs and job owner. Use a disposable Boat sandbox, no
live changes. Read `bench/README.md` and `research/beta-5-validation.md`.
Notify the coordinator as soon as the first `ref` pair has evidence, and
immediately on correctness failure. In particular check the 500-file broad
edit and that all break/fix notices and verdicts are correct. Preserve the
pair and partial evidence if it stops. No harness change; no need to retain a
sandbox after fetching the results. Report score changes and limitations.
Commit only the results directory and `bench/results/TREND.md` after private
material checks. No push. A new measurement needs the coordinator's decision.
