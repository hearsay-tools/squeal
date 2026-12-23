# Beta.5 follow-up: queue-only source waits (verification)

Use /worker. Repeat the procedure in `beta-5-r3-benchmark.md` with the
**new** pinned Rust candidate from the dispatch. The target is `@hooks`
(ref, wt-3, stress): the queue change is specific to named status waits.
Keep the default profile, 24 steps, three repetitions and the same TS
control. Record owner, machine and inputs. Report the first pair and any
wrong or late verdict immediately. Preserve the evidence, even if partial;
do not overwrite any earlier run. No other changes or pushes.
