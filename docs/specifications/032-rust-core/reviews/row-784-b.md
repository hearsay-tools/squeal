FAIL 6da131eb284c29bfad4f48f47a38ed41a1c1e647

032-784 / 032-787 together, six commits over `599a510842ad8e288dbb5208e5c921f5f0248afc`. One proven blocker in 784: a forgotten negative lookup leaves a **current pass** when plain Vitest fails. No separate fault shown in the `.git` kind check.

## Verification

Detached at the requested SHA. Matched the exported Rust, source, plugins and tests trees to Git on both builds. `pnpm install --frozen-lockfile`, `pnpm run lint`, `pnpm run typecheck`, `pnpm run build` succeeded; no tracked build diff. `pnpm exec vitest run test/runners/observe/{git-kind,temporary,unlisted}.test.ts test/code/gate/keep-rewritten.test.ts` passed 26 tests. `cargo build --release --locked -p squeal-cli` succeeded for both, each with its own runner host. SHA-256 from `/proc/<pid>/exe`:

| Build | Running daemon |
| --- | --- |
| Candidate | `027501b0042d6e29484234103320cdc7fa763be3d3a26a358b21c40f4efa9f48` |
| Base | `4afcea735c10a95b89a3aa9faf569e545680fc310adc91f0dd8eed7c3c0a42af` |
| Published stable 0.1.812 (Node 26.13.0) | `0adde40d1b7dfa57c8bc83cbc319758c3ec6ebba21363bb2fa752ea6b267ad1b` |

## Three ways to miss a later file

Ignore `tmp/`, leave `tmp/old` in place. In each test make `tmp/<case>` with recursive mkdir, assert each requested name is absent with `existsSync`, then try `rmdirSync` (only removes an empty folder). Use `squeal run tests --wait 15000`, check invocation markers and stored outcomes. From outside, recreate the folder with the indicated file. Wait two seconds, request the group again, check the stored result, stop the daemon and run the same tests with plain Vitest. All three kept a current pass; Vitest failed each one.

1. **Fourteen fixed names and a random lookup.** Also assert `!existsSync('absent-'+crypto.randomUUID())` outside the folder. Look for `n0` through `n13` inside. One run saved a pass; a second request queued nothing. Add `n13`. Still one invocation. Base instead answered unknown after three attempts because of the random lookup. Without that lookup, the fourteenth-name wrong pass also exists on base and stable.
2. **Conditional first use after warmup.** Check that `.git` exists. Ask for the fourteen names only if `flag` exists. Two initial runs, then add `flag` and append a comment to the test to ensure execution. The third run learned only `n0` through `n7`. Add `n13`: no fourth run. Base had no result at warmup because of `.git`.
3. **One fixed name on alternate runs.** Switch a mode file between B (ten missing names) and A (only `fixed`); also tested switching on a flag file's existence. Append a comment each phase. After B/A/B/A the candidate had run four times. Add `fixed`: no fifth run. The same incorrect answer occurred on base. An earlier B/A pair with fourteen names showed the saved inputs included the first eight B names but not `fixed`.

`rust/crates/squeal-engine/src/keying/own_names.rs:78` treats unused absent names as evidence of randomness. It can discard even a single new fixed name. `assembly/learn.rs` then removes that dependency. Keep a guard on the missing ancestor of each discarded name, or refuse reuse until the engine can prove it is still absent. Cover the three transitions above, including the first accepted result before any repeat.

## What held and limits

- Vitest caught later additions with two fixed names, fourteen directory listings, and fourteen file names requested on consecutive runs. It also caught changed contents and a new child in retained folders. Direct node:test failed on the added inputs, but both Rust versions missed ordinary filesystem lookups in the fixed-name node:test cases.
- Five positive controls passed directly and on the candidate: own file cleanup, a random folder with 30 lookups, a fresh missing name, `.git` kind, and a combination. Candidate Vitest took 1/1/1/2/2 runs respectively. The second request added zero runs on both Vitest and node:test. Base Vitest retried the fresh name, `.git` and combination three times each on that request.
- Review stopped at the coordinator's request after the reproductions. No completed during-run injection, 500-file repository comparison, full suite, affected-test verdict, CI or benchmark result.
