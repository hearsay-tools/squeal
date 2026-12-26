FAIL 9a24a25c38fe2c0a57b10a2212e96ce0ef7e70a3

032-784 / 032-787, 13 commits over `599a510842ad8e288dbb5208e5c921f5f0248afc`. One proven blocker in 784: two idle worktrees can keep running each other's tests. No separate blocker in 787. This verdict assumes the agreed recorder version increase at integration.

## Verification

Detached both revisions in isolation, Node 26.13.0, Vitest 5.0.3, Jest 30.2.0. `pnpm install --frozen-lockfile`, `pnpm run build` and `cargo build --locked -p squeal-cli` succeeded on both. `pnpm run lint` and `pnpm run typecheck` passed on head. Its build left a clean tree. Base regenerated plugin files; saved each build's runner host separately and restored the generated base files. SHA-256 from `/proc/<pid>/exe`:

| Live daemon | SHA-256 |
| --- | --- |
| Head | `ab4ccca6cb52cf1abff8d8291c804e04151aa8868975df45f57fb263bbd3d3fe` |
| Base | `e393a0d867e176f4bb3e2a7e5550145fef540568680a8cd8aa531953426955c8` |
| Stable 0.1.812 (Node) | `0adde40d1b7dfa57c8bc83cbc319758c3ec6ebba21363bb2fa752ea6b267ad1b` |

Head: `cargo test --locked -p squeal-engine --test assembly -- --include-ignored --test-threads=1 own_names later_names harmless_reads git_entry many_names scratch` passed 33; `cargo test --locked -p squeal-engine --lib forget` passed one. The daemon test target lacked fixture symbols without `dev-harness`; `cargo test --locked -p squeal-daemon --features dev-harness --lib forgotten` passed three. `pnpm exec vitest run test/runners/observe/{git-kind,temporary,unlisted}.test.ts` passed 36. No CI run for this SHA, affected-test verdict, full suite or scorecard benchmark available. Measurements below are targeted probes.

## B2 — Two worktrees never settle (proven)

In two linked worktrees of one clone, use the same test path and source. Before starting either daemon registration, put `A` in the tracked file `mode` in one tree and `B` in the other, with no trailing newline. Use Vitest or Jest and the runner's usual `test` and `node:fs` imports:

```js
test('probe', () => {
  const mode = fs.readFileSync('mode', 'utf8');
  for (let i = 0; i < 257; i++) {
    if (fs.existsSync(`opt-${mode}-${i}`)) throw Error('unexpected file');
  }
});
```

Leave all those names absent. Count invocations outside the worktrees. Request `squeal run tests --wait 22000` once in each tree, in order. Both requests returned success. No further edits or requests for 15 seconds. Both plain runners passed in both trees.

| Head, 257 names per tree | Invocations at 2 / 5 / 10 / 15 s | Marks saved at 15 s | `status --json` after 15 s |
| --- | --- | --- | --- |
| Vitest | 10 / 21 / 40 / 60 | 29 | One tree pending |
| Jest | 14 / 22 / 40 / 65 | 32 | Both pending |

With 256 names, head stopped at two invocations total. With 257, base stopped at four. Both controls kept both results current and saved zero marks. With 270 distinct scratch directories per tree the same churn also produced exit 3, “the daemon could not confirm status at the requested revision”.

`rust/crates/squeal-engine/src/keying/forget.rs:69` counts the other worktree's 257 still-needed misses as obsolete and creates a fresh mark. `rust/crates/squeal-daemon/src/inventory/shared.rs:208` removes those names from the shared set. The other tree follows the mark (`forget.rs:42`), runs again and forgets the first tree's names in turn. Only 257 of the 514 names survive each exchange. Retain the union of the latest reads of active worktrees and apply the bound to obsolete names only. Regress with two different modes, check that runs and marks stop growing, then add a previously missing file in just one tree and require only that tree to fail.

## B1 — Required before beta: raise the recorder version

All three previous Vitest cases passed the clean-store check: after adding `n13` in the random and conditional cases, or `fixed` after B/A/B/A, head reran and failed like plain Vitest. Base gave two unknowns and a stale pass respectively. Starting the unmodified head on that last base store queued zero files and kept the wrong pass. Both builds use version 8. Changing only `RECORDER_VERSION` to 9 in a copy of the head runner host with the same daemon queued one file, caught the failure and retained it on repeat. The coordinator will raise the version once at the join; keep the CI versions in sync. This is a release condition, not a second blocker under that assumption.

## Other results and cost

- Vitest and Jest caught later files under fixed UUID lookalikes, mocked UUIDs, a saved UUID reused on a later invocation, names checked before and after mkdir, two readers of the same name, and a caught missing import. After killing the daemon with SIGKILL and adding `A269/gone` in one tree, both runners on head failed that tree and passed its sibling. Base passed both. Both node:test builds missed ordinary filesystem lookups and the caught dynamic import in these fixtures; plain node:test failed. No new node:test regression shown.
- Vitest and Jest caught a file replacing the folder made for a missed child where base and stable kept a pass. All three caught a tracked file replaced by a folder while stopped. All three missed a later folder on a name the test itself wrote and a folder at a missed name inside a nested repository. Head accepted a `.git` kind check, refused the combined presence and `.git/my-marker` lookup, and caught a newly created nested `.git` folder.
- `squeal run tests <paths> --wait 240000` on 91 common Squeal test files (`openFixture` in Vitest tests or `.tmp` in node-test tests) passed on both builds. Both ran two batches of 91 initially; repeat and daemon restart each queued zero. No gain on that sample. One Vitest file checking 257 fresh timestamped names settled after one invocation on head; base was unknown after six invocations across two requests.
- Median milliseconds for ten alternating Node processes per build with each recorder loaded, timing the `existsSync` loop only (base → head): 100,000 repeated hits 201.4 → 199.7; 15,000 distinct misses 206.4 → 203.8; 15,000 fresh `randomUUID()` misses 254.7 → 293.5 (about 2.6 µs extra per call).
- Ordinary projects, 30 files per runner: base → head → restarted head → base changed zero of 90 keys and ran zero extra files. Simulated version 9 changed and reran all 30 Vitest and 30 Jest files once each, zero node:test files. Restart and rollback ran none; rollback restored all original keys.
