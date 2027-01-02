# 032-1194: ten tool hooks after HEAD moves, 2026-12-30

**No hook change.** In [run 52725103814](https://github.com/hearsay-tools/squeal/actions/runs/52725103814)
the proposed base beat stable by at least 473 ms in each of the 12 paired
sequences after HEAD moved. Even beta.256 did not reproduce the seven waits
of [run 52696587222](https://github.com/hearsay-tools/squeal/actions/runs/52696587222).
This does not prove the delay is gone in Squeal's own repository or isolate
an effect of row 1199.

Each cell is **median sum of ten / longest single hook** across three rounds,
in ms, including process startup. [Individual times](times.csv) are in run order.

| Before the hooks | Base | beta.256 | Stable |
| --- | ---: | ---: | ---: |
| Quiet control | 89 / 11 | 87 / 10 | 566 / 60 |
| Edit, test passes, commit that edit | 293 / 238 | 323 / 248 | 844 / 181 |
| Empty commit | 289 / 216 | 331 / 253 | 823 / 161 |
| Amend its message | 344 / 272 | 361 / 289 | 837 / 164 |
| Switch to a branch that fails | 104 / 14 | 102 / 15 | 902 / 171 |

On the base, only hook 1 after each commit waited for HEAD (145–209 ms in
the daemon log). Hooks 2–10 each took under 11 ms. After switching, the ten
base hooks said nothing and all 3,000 keys for that worktree were withdrawn
at the tenth reply. The named test then reported the new failure, exit 1,
on all nine fixtures. No hook on the base claimed the old pass was current.

## Repeat on a disposable GitHub runner

Use Ubuntu 24.04, Node 26.13.0 and three sibling checkouts: `head` at
`3481f46177`, `beta` at `9ccf0532af`, `stable` at `squeal--v0.1.812` (use
its committed bundle). In both native checkouts run `pnpm install --frozen-lockfile`,
`pnpm run build`, then `CARGO_BUILD_JOBS=4 CARGO_PROFILE_RELEASE_OPT_LEVEL=2 cargo build --locked --release -p squeal-cli`
in `rust`. From their common parent run `python3 -u path/to/hook.py` with
`TMPDIR` set to an empty writable directory. See the run's workflow at
`1ff596972a`. The probe prints one `WALL` array per sequence; rounds there
start at zero, in the CSV at one.

Each round rotates the version order. Each version starts a fresh store and
three linked trees of 3,000 Vitest 5.0.3 files each, `lookup-only` at start.
Wait for all keys, not 9,000 test results. Only one file imports the changed
input. The same session in the first tree calls `PostToolBatch` ten times
without pauses after each operation. Key counts and the execution marker
are read after the tenth reply, outside the timed interval.
