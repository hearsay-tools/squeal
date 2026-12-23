# Probe: idle scope across a withdrawal cut (032-406)

**Throwaway.** Research probes, not product tests. Never merge them into
`rust/`. They print `PROBE` lines and pin almost nothing, so a pass means
only "ran to the end". Read the outcome from the printed lines.

`idle-cut-probe.patch` applies to `77c3342ab2` from the repository root
(`git apply`). It adds two files under
`rust/crates/squeal-daemon/tests/service/idle/` and one `mod` line each to
`idle/live.rs` and `idle/history.rs`. These are library unit tests:

```text
export GIT_NO_REPLACE_OBJECTS=1
pnpm install --frozen-lockfile          # committed plugins/claude-code/dist is used as is
cd rust
N26=$(readlink -f ~/.nvm/versions/node/v26.13.0/bin/node)
N22=$(readlink -f ~/.nvm/versions/node/v22.19.0/bin/node)
# isolated HOME, XDG_*, TMPDIR; canonical SQUEAL_NODE and matching PATH
PATH=${N26%/*}:$PATH SQUEAL_NODE=$N26 SQUEAL_PEER_NODE=$N22 \
  cargo test --locked -p squeal-daemon --features dev-harness --lib \
  -- --ignored --test-threads=1 --nocapture withdrawal
```

Swap `N26` and `N22` for the floor-primary pairing.

The 404 overlay: replace `rust/crates/squeal-daemon/src/results/inventory.rs`
with `git show d16a96d889:<that path>` minus its last three lines (the
`#[cfg(test)] mod tests;` include). The only product difference is the `KEYS`
statement.

| Case | What it does | Path |
| --- | --- | --- |
| `c0`, `c1` | Same steps, no withdrawal | control |
| `r1`, `r2`, `r3` | Withdrawal held by an unparsable `squeal.config.json` | reachable |
| `r4` | Owed `Key(K)` on a failing flight; `.gitignore` edit or new test file commits a full withdrawal; Pending polls spin, re-arm after a miss | reachable |
| `r5`, `r6` | EndTurns spin through the same window; `r6` file has an earlier outcome | reachable |
| `r7` | Untold pass-to-fail news on `y`; plain EndTurn inside the window | reachable |
| `f1` | Claude Stop (Fast) inside the window | reachable |
| `t1` | Withdrawal between the Pending read and the guarded Trim submit | torn guard |
| `i1` | Durable row set to `(NULL,NULL)` behind a running flight, engine untouched | injected |
| `h1` | `r4` plus an injected durable `running` claim, for 404 | injected precondition, reachable cut |
| `h2` | History route: stopped root's row `(NULL,NULL)` or `(NULL,queued)` via SQL, real `history_idle` | synthetic store, real guarded path |
| `m1` | Mixed K2 and NULL | inconclusive (see report) |

`r4` re-arms at once after a refused poll. The OpenCode client re-arms 1 s
later (`rust/shims/opencode/turns.mjs:116-147`). That makes the probe the
worst case for timing, not a different path.
