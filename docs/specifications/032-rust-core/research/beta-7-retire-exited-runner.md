# 032-476: stop with an exited runner still in the inventory

[475](beta-7-offline-stop.md) distinguished a lost session removed by the
next call from one left idle until stop. On `ad0b822e32`, the latter
returned the first loss as a new close failure. This repairs that case,
not every possible cause of the [433 stop error](beta-7-package-r4.md).

## Decision

`connect/pump.rs` publishes the local SSH child's `try_wait` status only
on the exit path. `connect/channel.rs` stores the observation time with
the **first** loss. A timeout followed by an exit stays a timeout. EOF
without status is insufficient. Neither a diagnostic nor pump completion
proves a child was reaped. This says nothing about guest liveness.

`lane/sleep.rs` takes the cutoff at entry to that lane's shutdown. Only
an exclusively owned, published idle session with no cached close is
eligible. For an exit recorded strictly before the cutoff there is no
child to ask. Require a positive completion from that same pump within
the existing bound. A timeout or disconnect fails retirement even if
`lost()` still names the old exit. Continue to drain activity and close
the local adapter. Direct host and exec clients, a shared or comparing
session, idle sleep and pool-only shutdown keep strict close. No new
reply, retry, change to loss reporting, or provider policy.

## Checks (2026-12-22)

Disposable Linux x64 Boat. Isolated HOME, XDG and temp. Uninstrumented
`CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked -p squeal-cli --bin squeal`.
Same synthetic command pool and local wire peers as 475, not an installed
run. `python3 probes/probe.py rust <case> <version>` with the saved base
binary, then `trace` to select the freshly built binary **without** the
trace patch. Base order 26.13.0 then 22.19.0, fixed order reversed.
Both Node versions agreed. One stop per fixture.

| Case | Base stop / mark | Fixed stop / mark |
| --- | --- | --- |
| `mix-edit`, `mix-idle`, `single-idle` | 1 / no | 0 / yes |
| `single-edit` | 0 / yes | 0 / yes |
| `mix-vitest`, `single-up` | not run | 0 / yes |
| `single-reject`, `single-break` | not run | 1 / no |
| `single-failrelease` | not run | 0 / yes |

Zero result rows in all 8 base and 18 fixed cases. After loss the 10
fixed outage samples still showed every file unknown. When only Vitest
exited the other peer received Close. In each fixed case, external
`strace -f` showed one stop, daemon exit 0 and one provider release
exiting 0 except for the two deliberate release failures (7). `pools list`
showed detached and zero leased. An exclusive transaction on the worktree
lock database was available. A mark alone does not establish release.

On both Nodes the base with `lane::close::` and `connect::transport::loss::`
failed only `earlier_child_exit_does_not_fail_retirement` (9 passed, 1
failed, exit 255 reported as loss). Final checks in `rust/`:

```sh
cargo test --locked -p squeal-remote --test remote -- lane::close:: lane::concurrent:: lane::lifecycle:: lane::peer:: connect::transport::loss:: # 27 passed per Node
cargo test --locked -p squeal-remote --lib -- connect::channel::tests:: # 2 passed per Node
cargo fmt -p squeal-remote -- --check # 0
cargo clippy --locked -p squeal-remote --all-targets -- -D warnings # 0
```
