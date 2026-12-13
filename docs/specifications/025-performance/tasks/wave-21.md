# Wave 21: restore the CI fast-forward fixture (025-66)

Use /worker. Repair the benchmark only. Read 025 D8, 018 D9/D31 and [the paired reproduction](../../018-ci-and-shared-results/research/bench-ff-ci-export.md).

Start at `bench/run-cell.mjs:ciImport`. Let the new upstream worktree settle for 2,200 ms after setup and before `ci record`, outside timed phases. Never override certification. Stop the CI chain at the first failure, including export success without a file. Preserve useful part diagnostics outside `work` on failure without copying the checkout. The scorecard must fail setup, not count skipped steps as additional failures or time a skipped import. Keep historic results readable.

Own `bench/` excluding results and `test/bench/`. Keep the change small. Test first with deterministic timing and command-order assertions, success and failure paths. Run affected tests on Node 26 and 22.19. No product, plugin, board or published result changes. Coordinator runs the paired `ff-ci` on 0.1.810 and 0.1.811 and checks each import, not only exit codes.
