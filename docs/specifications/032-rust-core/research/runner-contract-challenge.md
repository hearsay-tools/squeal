# Runner contract challenge

Source examined: commit `afa251cac3` (the source tree named by row 032-720). Every verdict below is `read in source code` at that commit. `C` means confirmed, `W` means wrong, and `ND` means not decidable from this Rust source. A wrong cell includes the smallest counterexample.

## Contract rules

| Rule | Verdict and source |
| --- | --- |
| 1. An interrupted file never counts as a pass. | **C**. `run/flight.rs:57-66` classifies only a delivered cut with an incomplete completed-file list as interrupted; `run/flight.rs:267-285` maps interrupted, lost, timed-out and cancelled reports to non-report completions. `outcomes/report.rs:306-317` makes an uncompleted selected file `Missing`, `Cancelled`, `TimedOut`, `Lost` or `Unknown`, never accepted. |
| 2. Delivery is stated, never assumed. | **C**. `host/mod.rs:235-257` returns a `CancelDelivery` for JS and rejects non-`Stop` on native forms. `run/flight.rs:202-220` records the routed handoff and receipt result separately, and errors when either receipt or run exceeds the grace. `runner/run.rs:20-40` defines the boolean receipt and its negative acknowledgement. |
| 3. A stop-only host is never sent another cause than `Stop`. | **C for production paths**. Native forms reject every other cause at `host/mod.rs:246-255`; `quiet.rs:203-225` converts every routed scheduler cut to `f.cancel(...)`, which uses `Stop`. The public test/control method `run/flight.rs:97-105` can be called with another cause and then returns `Unsupported`; no production caller of that method was found at this commit. |
| 4. Every completed file names where it ran, including fallback. | **C**. Routed reports are converted to per-file machine names by `remote/proof.rs:97-155` (`fileRemotes` is checked per file); `run/poll.rs:61-69` stores that map before results are settled, and `run.rs:112-120` uses it for each file. A local result is the explicit absence of a remote machine. |
| 5. Losing a host costs only its own runs when the engine owns the loss. | **C**. `gap.rs:246-267` marks only flights for the failed part as lost and records the gap; `gap.rs:218-244` replaces only that host with `Host::Failed`. Private/routed ownership is excluded from engine containment at `gap.rs:220-228` and `249-257`. |
| 6. After shutdown nothing is left; cleanup failure is reported. | **W**. `shutdown` starts a detached reaper (`host/worker/retirement.rs:123-160`) and can return on its deadline while cleanup continues. More directly, a dormant listing timeout returns from `remote/dormant/mod.rs:63-75` without joining the thread; its child and permit can remain. The same method prints the timeout instead of returning it. `remote/mod.rs:43-55` also prints a remote-release failure from the drop path. |

## Runner facts

| Fact | Vitest | node:test | Jest | pytest | Asked/source |
| --- | --- | --- | --- | --- | --- |
| `id`, `key`, `name` | **C** `policy/runners.rs:18-46` | **C** same | **C** same | **C** same | `policy/runners.rs:18-46` |
| `native` (no Node host) | **C** `assembly/config.rs:69-80,102-110` | **C** same | **C** same | **C** same | `assembly/config.rs:69-80,102-110` |
| `own_node` (project can pin Node) | **C** `assembly/config.rs:195-205`; project probing is only `nodeTest` | **C** `assembly/executable.rs:180-212` | **C** `assembly/config.rs:195-205` (no project pin path) | **C** `assembly/config.rs:195-205` (no project pin path) | `assembly/executable.rs:180-212` |
| `slot` (files in one backlog slot) | **C** `assembly/host/mod.rs:75-89` (`None`) | **C** same (`Some(1)`) | **C** same (`batchSize`, default 5) | **C** same (`batchSize`, default 5) | `assembly/host/mod.rs:72-103` |
| `separate_pass` | **C** `assembly/drive.rs:212-237`; `run/launch.rs:66-114` | **C** same source, no non-Vitest beside path | **C** same | **C** same | `assembly/drive.rs:212-237`; `run/launch.rs:66-114` |
| `startup_reads` | **C** if `observe` | **C** never | **C** if `observe` | **C** always | `assembly/run/claims.rs:63-70`; container override is `Spec::Container` in `assembly/run/claims.rs:66` |
| `imports_can_be_missing` | **ND**. The Rust engine accepts either `Some` or `None` for a JS closure and contains no Vitest adapter implementation (`assembly/complete.rs:65-70`). | **C** yes: the missing-import case is explicitly tolerated only for node:test (`assembly/complete.rs:62-70`). | **W**. The source says Jest “never supplies imports” (`assembly/complete.rs:62-70`), so a Jest closure is a direct missing-import counterexample to the table's `no`. | **W**. Native discovery constructs closures with `imports: None` (`assembly/host/mod.rs:122-145`), and pytest graph discovery only fills paths (`assembly/host/graph.rs:23-29`). | `assembly/complete.rs:62-70`; `assembly/host/mod.rs:122-145`; `assembly/host/graph.rs:23-29` |
| `dormant_listing` | **C** `assembly/remote/dormant/mod.rs:142-151` | **C** same | **C** no: the guard rejects Jest | **C** no: the guard rejects pytest | `assembly/remote/dormant/mod.rs:142-151` |

**Wrong runner cells:** `imports_can_be_missing.Jest` and `imports_can_be_missing.pytest` are wrong. `imports_can_be_missing.Vitest` is not decidable from this Rust source, so the draft's `no` is unsupported rather than confirmed.

## Place facts

| Fact | JS here | JS routed | pytest here | pytest routed | Container | Process |
| --- | --- | --- | --- | --- | --- | --- |
| `cancel` | **C** any cause with receipt, `host/mod.rs:241-245` | **C** Stop only, receipt/handoff later, `host/mod.rs:246-255`; `run/flight.rs:202-214` | **C** Stop only, `host/mod.rs:246-255` | **C** Stop only, `host/mod.rs:246-255`; routed run is `Run::Native` at `host/routed.rs:314-320` | **C** Stop only, `host/mod.rs:246-255` | **C** Stop only, `host/mod.rs:246-255` |
| `producer_proof` | **C** session evidence, `assembly/complete.rs:306-315` | **C** lane evidence, `assembly/host/routed.rs:262-269`; `remote/proof.rs:97-155` | **C** per-run worker proof, `assembly/scan/proof.rs:6-20` | **C** lane/native admission, `assembly/host/routed/native.rs:64-88,139-180` | **C** per-run worker proof, `assembly/scan/proof.rs:6-20` | **C** none: process discovery has no admission (`assembly/host/worker.rs:188-217`; `assembly/scan/proof.rs:11-20`) |
| `loss_owner` | **C** engine, `assembly/gap.rs:246-267` | **C** lane, engine excludes routed hosts, `assembly/gap.rs:249-257` | **C** engine, `assembly/gap.rs:246-267` | **C** lane, same exclusion, `assembly/gap.rs:249-257` | **C** engine, `assembly/gap.rs:218-244` | **C** engine, native worker loss goes through `assembly/host/events.rs:45-52` and `assembly/gap.rs:246-267` |
| `keeps_walks` | **C** `assembly/scan/cache.rs:62-103` | **C** when `native.is_none()`, same lines | **C** no, `assembly/scan/cache.rs:71-75` | **C** no for routed pytest (`native` is present), `assembly/scan/cache.rs:71-75` | **C** no, same lines | **C** no, same lines |
| `partial_listing` | **C** yes | **C** yes only for routed JS, `assembly/scan.rs:148-152` | **C** no | **C** no (`r.native.is_none()` fails), `assembly/scan.rs:148-152` | **C** no | **C** no |
| `exclusive` (nothing beside it) | **C** no, `assembly/drive.rs:212-237` | **C** no, `assembly/host/routed.rs:163-170` | **C** no, `assembly/host/python.rs:119-125` | **C** no, `assembly/host/routed/native.rs:153-181` | **C** yes, `assembly/drive.rs:215-217`; `assembly/plan.rs:169` | **C** no, `assembly/host/worker.rs:219-240` |
| `needs_node` (worktree Node) | **C** yes, `assembly/config.rs:102-110` | **C** yes, routed still `Spec::Js`, `assembly/config.rs:158-177` | **C** no, `assembly/config.rs:102-110` | **C** no, `assembly/config.rs:137-147` | **C** no, `assembly/config.rs:102-110` | **C** no, `assembly/config.rs:102-110` |
| `confirms_refresh` | **C** yes, `assembly/confirm.rs:14-24` | **C** no, `assembly/confirm.rs:49-59` | **C** no, `assembly/confirm.rs:14-24` | **C** no, `assembly/confirm.rs:49-59` | **C** no, `assembly/confirm.rs:20-24` | **C** no, `assembly/confirm.rs:20-24` |
| `evidence` | **C** local, `assembly/run.rs:112-120` | **C** remote per file, `assembly/remote/proof.rs:130-155` | **C** local, `assembly/run.rs:112-120` | **C** remote per file, `assembly/remote/proof.rs:130-155` | **C** local, `assembly/run.rs:112-120` | **C** local, `assembly/run.rs:112-120` |

The place table has no additional wrong cells. Its `cancel` and `producer_proof` labels describe the ownership boundary, not a promise that a remote transport cannot fail; `run/poll.rs:71-107` shows the failure is surfaced or handed to the lane according to that boundary.

## Sources and limits

All paths above are from `afa251cac3`; no current-worktree Rust source was used. This is a source challenge only. I did not run tests, builds, or a provider probe. The only undecidable cell is Vitest's `imports_can_be_missing`: the Rust side has the optional wire field, but the Vitest adapter that populates it is outside this source tree.
