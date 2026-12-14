# Open rows: Feature 032: Rust core

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/032-rust-core.md`.

## Feature 032: Rust core

Spec folder `specifications/032-rust-core/` (stage: approved 2026-12-11; ADR `decisions/0006-rust-core-rewrite.md`). Research: `research/frozen-store-and-keys.md`, `research/wire-and-cli-contracts.md`, `research/toolchain-and-platform.md`. Coordinator `4987e069` for Waves 7 to 9. Waves 10 to 12 are the roadmap of spec D12; their rows are written when the wave before them is reviewed. `rust-parity` rows (spec D3, D13) go under their own heading below as TypeScript fixes arrive.

### Carried to Wave 7 and later (coordinator `4ff61713`, 2026-12-13)

Waves 0 through 6 are on main. The human commissioned Waves 7 to 9 after the development daemon measurements. Stop before Wave 10. No shipping. See `quality/2026-12.md`, `quality/2026-12-2.md` and `quality/2026-12-3.md`. D14 settles the environment and VT decisions. Notes the next briefs must carry (details in `specifications/032-rust-core/status.md`):

- Read `reviews/wave-6-r3.md` and `rust/crates/squeal-daemon/src/service/NOTES.md`. `squeal-dev` is a private driver, not a shipping command. Use only explicitly initialized scratch clones. Supply the worktree environment again on registration. Pin both server and registration across waits. Never replay a mutation on an ambiguous reply. A quiet owner has no current claim. Require a fresh view and verify actual outcomes.
- 032-57 stays open. `squeal-daemon/tests/live/NOTES.md` maps 12 vectors to real launch and socket operations. Still prove the public `start` record, claim, predecessor-only stop, timestamps, version, output and exit, including no extra waiter or residual claim.
- Keep the lifetime guard through socket and writer shutdown. Linux user scope is separate from the `setsid` fallback, which does not move cgroups. Avoid unrelated forks in a future launcher holding a claim: a child can keep a close-on-exec lock until exec. A socket with unsafe mode is not evidence of absence.
- D14: #379 tracks the replacement patch exception. Triage decides timing relative to cutover. The original hard-link edits are covered.
- Preserve exact snapshot evidence and acknowledgements, including unnumbered changes. Withdraw invalid keys in the transaction, not at a later refresh. Never wait for external work inside a transaction. Keep u32 path ids and metadata digests. The SQLite errors the reader does not map are not proven unreachable. `worktree_exits` applies to one engine, not the clone.
- `reviews/wave-6-r2.md` S1: unrelated growth no longer displaces a published waiter, but before first publication the engine still fences every project. Inject growth between cold discovery calls and count first publication and offers before attributing delays. Keep relevant growth and config-switch tests. Two Local slots are not a hard execution cap: Unleased edits count against later grants.
- 032-71: compare the [first smoke](../../specifications/032-rust-core/research/wave-6-smoke.md) with the [repeat after repairs](../../specifications/032-rust-core/research/wave-6-smoke-r2.md). Time the first publication separately from the first result. Identify transient children and idle writes. Wave 10 needs a matched launcher benchmark with code and lint work.
- Later: 032-24 to 032-28 wait for their own ports. Older code and lint stores stay `KNOWN` gaps until cutover (D8). The command path that harness lines print is decided at cutover (D12 Wave 11; three `KNOWN` gaps on both binaries).
- Running commands: path lists go to git on stdin or under a byte bound, never unbounded argv (rows 032-24, 032-27, 032-28; 032-29 landed). `squeal-exec` copies Node's `execFile`/`spawnSync` exactly, so a `docker` or `git` that ignores SIGTERM hangs TypeScript and Rust alike. A bounded wait belongs in both, as a TypeScript fix plus a rust-parity row.
- Accepted exceptions: the local time zone under a `TZ` Node rejects (`squeal-zone` NOTES), and `compare_utf16`'s private-use clamp next to a lone surrogate (`squeal-code` NOTES).
- Known divergences recorded in NOTES: `ps-source`'s `tree.ts` drops a BOM; `ps-model` deep JSON and a lone-surrogate escape in store values. Text `ps` (without `--json` or `--locks`) exits 2 in this build.
- TypeScript wording bug: `src/core/ps/work.ts` prints "its record, token and last use are has a format this release does not know"; a maintenance fix regenerates six lines of `test/contracts/ps-snapshot/`.

### Wave 7: native hooks and in-process adapters

`tasks/wave-7.md`. Private scratch only. Q numbers from `quality/2026-12-4.md`. Matched launcher cells in Wave 10, not against an unchanged TS plugin.

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-79 Bounded projection | review | Q1 engine and service file detail | Cap before copies, preserve counts and fence peer and registration changes |
| 032-80 Request rules | review | Q4–5 socket and registration | One literal settings equality and one set of request bounds proven at both entries |
| 032-81 Cold discovery | review | Q2 engine scan before first inventory | Count first publication and offers under unrelated growth. Fix reproduced loss without weakening relevant growth fences |
| 032-82 Idle journal | review | Q7 ordered no-op passes | Separate no-op and changed jobs. Avoid needless write locks where safe without skipping stale cursor and withdrawal checks |
| 032-83 Hook exchange | review | Typed hook payload and Q6 dependency | Strict codec, bounded events and exact verdicts with JS examples |
| 032-84 Shell oracle | review | Selected runtime 0.1.811 | Golden shell cases checked by production TypeScript adapters cover controls and bytes |
| 032-86 Native shell adapters | review | H shell entry, controls, output and receipts | Native replay matches all 114 cases and trait table |
| 032-87 Consumers | review | D transaction-local lifecycle and slot updates | Seed, owe, park and sweep correctly across replacement, resume and independent sessions |
| 032-88 Test delivery | review | H delta, provenance and formatting | Ordered transitions and held updates match production TS vectors |
| 032-89 Side stores | review | D code and lint evidence for hooks | Seeded stores match Stop and acknowledgement races, including unseen failures |
| 032-90 Pre-tool | review | H command recognition, resolution and denial | Compare TS decisions. No denial on partial or stale test evidence |
| 032-91 Hook transport | review | D socket and lifecycle-only socketpair | Strict frames, routing, deadline and lifecycle isolation under concurrent calls |
| 032-92 JS socket client | review | Thin client for Pi and OpenCode | Bound calls and votes across EOF, cancellation, stale endpoints and interleaving |
| 032-93 Registration and context | review | H header, primer and supplemental text | TS vectors for registration, liveness and lateness preserve orders, marks and commands |
| 032-94 Stop policy | review | H fast, slow, idle and wake decisions | Prove deadlines, holds, turn changes and handoff races under controlled clocks |
| 032-95 Receipt authority | review | D reservations, waits and verdicts | No late submissions after retirement or cross-votes. No occupied lane between polls |
| 032-96 Continuation wire | review | D, H and JS client | Rotating wait pins and explicit Pi registration handover survive multi-poll and mixed news |
| 032-97 Pi shim | review | In-process Pi host | Delivery and rearm respect host deadlines, consumer isolation, disposal and handed registrations |
| 032-98 OpenCode shim | review | In-process OpenCode host | Parent lookup, ordering, idle and abort races proven on Node and Bun |
| 032-99 Session roots | review | D private shell routing | Fast gates, retained root and child routing survive cwd changes and competing updates |
| 032-100 Native invocation | review | D client and OS ports | Real stream receipts, timeouts, waiter and socket pins through poll and vote |
| 032-101 Live evidence | review | D registration and E assembly | Bounded fresh check projection, group requests and withdrawals with both Node pins |
| 032-102 Main test snapshot | review | D test news joins | Actual scratch transitions, history, validity, view marks and exact patches |
| 032-103 Settlement | review | D effects and turn updates | Prove submission, lost replies, turn changes and conditional side effects |
| 032-104 Lifecycle | review | D registration service | Durable open before ensure, offline end without launch and same-generation cleanup |
| 032-105 Context facts | review | D header data | Registration, holds, edit and late marks from actual scratch and per-worktree facts |
| 032-106 Command evidence | review | D pre-tool facts | Resolve and verify selection, policy and JS matching before conditional denial |
| 032-107 Guarded renewal | review | H, D socket and JS client | Allow only explicit old-to-new generation on a direct shims-only debt renewal |
| 032-108 Native CLI binding | review | Private scratch fixture and shell invocation | Process gates, pinning, registration before ensure and end without launch |
| 032-109 Hook service | review | D lifecycle, registration and retirement | Live owner binds generations and fences all accepted writes before reuse |
| 032-110 Delivery assembly | review | D reports and exact held bundles | Seeded registration and ordered news survive missed output, concurrent edits and debt suppression |
| 032-111 Pinned decision inputs | review | D evidence adapters | Real engine and scratch agree, changed proof refuses current claims |
| 032-112 Shim renewal | review | Pi and OpenCode callbacks | Only explicit bound renewal replaces the original generation, never on a late reply |
| 032-113 Session settings | review | D native pre-engine transport | Live owner without registration receives explicit settings, no env in H or shims |
| 032-114 Registration adapter | review | D common lifecycle calls | Seed and side policy at offline and live boundaries, no ambient inputs |
| 032-115 Stop facts | review | D evidence for H Stop policy | Required groups, holds, turns, idle and clean-edit proofs from real scratch |
| 032-116 Waiter exclusion | review | D Claude lock lifetime | One waiter across startup grace and sweeps, safe end and expiry cleanup |
| 032-117 Before-tool decisions | review | D pinned command and regression driver | Real durable denial winner, held peek and guarded resume |
| 032-118 Ordinary event decisions | review | D start, collection, prompt and tool events | Paid, missing, repeated and handed actual consumer paths |
| 032-119 Fast Stop | review | D fast Stop and Pi settle | News, handoff and guarded end under contention |
| 032-120 Slow Stop | review | D waiting entry | Required requests, turn and hold precede delivery |
| 032-121 Idle decisions | review | D idle wake and end-turn | Cancellable turn-pinned wait with actual rekey and trim |
| 032-122 Common projection | review | D delivery and Stop read adapter | One observation per step with immediate guards and independent sides |
| 032-124 Report budget | review | H and D disclosure limits | Real boundary cases preserve speech, commands and exact charges |
| 032-125 Confirmation | review | D registration and engine | Unobserved change invalidates a current claim without rotating unchanged guard |
| 032-126 Stop report text | review | D captured fast and slow reasons | Ordered evidence and commands with actual news or status |
| 032-127 Control and continuation owner | review | D live receipt control and shared poll clock | Bound polls, votes and cancellation through real authority and writer |
| 032-128 Loss cuts | review | D reset-only prompt and nested fast effects | Refused and lost news preserve TS effect timing |
| 032-129 Historical waiter | review | D durable Idle selection | Committed matching-key wake without a currency claim |
| 032-130 Stop preflight | review | D trusted stop, launch and edit evidence | Conditional per-root marks and warnings without unauthorized launch |
| 032-131 Live fixture | review | D process test support | Real CLI, paired clones, daemon, debt and clean shutdown with private shims |
| 032-132 Hook parity gate | review | Rust parity workflow | Real ignored hook tests and JS shims on both Node pairings |
| 032-133 Durable turn identity | review | Scratch Main turn stamp | Same-byte retake cannot revive earlier observations across owners |
| 032-136 Mixed flight proof | review | D registration and view | Settled proof while an unrelated JS flight is still blocked |
| 032-137 Kept provenance | review | Lifecycle and paired prepare | Header versus primer choice from committed keep disposition, never guessed |
| 032-138 Native start through tools | review | Real CLI and service | All three adapters, debt through payment, edits and denial |
| 032-139 Native Stop and idle | review (reverse pair still loses Slow, 171) | Real CLI, service and producer | Fast and slow, waiter, child, interrupt, loss and cancellation |
| 032-140 Pi with service | review | Real callbacks and socket | Accepted or rejected text and durable marks through idle and shutdown |
| 032-141 OpenCode with service | review | Real callbacks and socket | Main, child, recovery and wake fencing against replacement |
| 032-142 Suspend private authority | review | D lifetime and receipt experiment | Output cannot starve launch, old private vote cannot cross any other owner |
| 032-143 Recorded Stop basis | review | D verified history decision | 135 matrix, guarded actions without current claims |
| 032-144 Exact child leave identity | review | D consumer and child departure | Repeated same-ms mark invalidates old clear and removal |
| 032-145 Inactive-root history authority | review | D live registry | No engine on this root, cross-root and engine-arrival fences hold |
| 032-146 Trusted history presence | review | D scratch evidence | Separate requested stop, prior registration grace, edit/read and outage |
| 032-147 Relative Before cwd | review | Native invocation | Resolve against the literal entry base and never an adjacent worktree |
| 032-148 First Stop timing | review | D unregistered fast observation | Registration follows pending grace and includes the failure from that wait |
| 032-149 Native admission codec | review | D private socket | Typed prelude, exact live or absent-root admission and bound controls |
| 032-150 Carry child leave proof | review | D settlement | Committed identity survives through conditional departure, not just timestamp |
| 032-151 Private operation channel | review | D inherited socketpair | Dedicated bounded child, no Ready, detached work or launcher coupling |
| 032-152 Recorded Stop reporting | review | D stop_text | Recorded policy reasons with truthful counts, timestamps and uncertainty |
| 032-154 Concurrent denial proof | review (shared publication red, 168) | D live Before adapter and race fixture | Prove two competing reservations with one durable winner and two subsequent silent calls |
| 032-156 Preserve competing Slow wait | review | D receipt and continuation controls | Fast writer overlap cannot lose slow checkouts or authorize stale actions |
| 032-157 Preserve Slow observation | review | D Slow and 122 recheck | A JS completion during inspection cannot consume the only hold opportunity |
| 032-158 Stale socket fixture | review | D socket test isolation | Listener lifetime proven in isolation under parallel Cargo without weakening ownership |
| 032-159 Child departure join | review | D Fast, vote and departure | Exact committed mark controls immediate and accepted effects through final removal |
| 032-160 Common event context | review | D service call, fences and sources | Real live, peer history and private event scope without synthetic engine or Ready |
| 032-161 Native caller routes | review | D invocation and private client | Consume first answer and send controls on the original engine, peer or inherited pair |
| 032-162 Prelude comparisons | review | D consumer and settlement | Exact turn and leave priors for record, leave and preflight, compared not adopted |
| 032-163 Registration evidence | review | D context seed | Preserve recorded counts, origins and group marks independent of readiness, bounded exact proof |
| 032-164 Recorded registration speech | review | H header | Distinguish recorded matches from workspace truth without dropping actions, findings or remedies |
| 032-165 Confirm published registration | review | D hook_view and registration | Confirm same engine cut without refresh, no wait on JS or manufactured proof |
| 032-166 Silent child vote | review | Native child envelope and invocation | Codex suppressed child report can be settled but other silent answers cannot carry votes |
| 032-168 Publish before replying | review | D registration owner | Fresh success cannot outrun its ready observation even if the driver pauses immediately |
| 032-170 Recorded delta join | review | D Stop news and policy | Typed recorded counts and tiers before admission; guards and exact acknowledgements survive |
| 032-172 Absence across owners | review | D consumer registration | Bounded scratch witness detects open then end before first Stop admission without a synthetic pin |
| 032-173 Fresh presence sampling | review | D hook_read and live drivers | Sample the pinned presence after refresh and before projection; both overlapping handoffs survive |
| 032-174 Recorded Stop marks | review | D context delivery | Accepted recorded groups and slow tiers pay actual reported classifications, not manufactured not-run |
| 032-175 Registration presentation | review | D 118 collect, 163–165 | Paid speech is confirmed at its seed or explicitly historical, preserving debt and votes |
| 032-176 First Stop sides | review | D surfaces and lifecycle plans | Both side lines and exact seed patches can be frozen before irreversible registration |
| 032-177 Registration overflow | review | H header admission | Fit actionable registration overflow with truthful disclosure and intact command and failure contracts |
| 032-178 Native invocation join | review | D invocation | Native decisions and exact output votes use 161 without duplicate Prepare or route reselection |
| 032-179 Native service admission | review | D service and hooks | Only an exact target, settings and prior reach checked drivers or controls; no fallback or repeated prelude |
| 032-180 Native prelude actions | review | D event owner | One confirmed record, leave or preflight result on the actual owner before launch or later admission |
| 032-181 Private admission | review | D inherited event child | Single native request and exact suspended verdict, authority released across output, no listener |
| 032-182 History effect fences | review | D driver effects | All historical immediate actions compare owner evidence at mutation, never on a later held vote |
| 032-184 Trusted launch decision | review | D presence preflight at owner | Git outside scoped lifetime, guarded conditional legacy compare on same root, no launch from ambiguity |
| 032-185 Native registration budget | review | H shell and header composition | Expose exact room for registration before host capping and prove intact emitted paragraphs |
| 032-186 Seed before launch | review | D lifecycle opening and 146 | Registration with no engine uses exact grace or requested-stop evidence inside guarded Open |
| 032-187 Native target selection | review | CLI engine and fixture launcher | Verified server continuity, exact engine or explicit inactive route, no fallback on transition or ambiguity |
| 032-188 Fresh through settlement | review | D registration owner | A result awaiting journal acknowledgement does not convert an ordinary Fresh to a failed confirmation; no weaker comparison or blocked JS host |
| 032-189 Unbound policy state | review | H waiting Stop | Export only bounded unfinished policy progress and restore it once into the actual turn, retaining elapsed time, Git stage and spent names |
| 032-190 Observer time | review | D private observer | Charge elapsed setup, Git and transit from trusted monotonic evidence on both target platforms, refuse uncertainty |
| 032-191 Handoff identity | review | D consumers and settlement | Equal-ms End invalidates old handoff evidence without invalidating the first waiting entry or rotating on Trim |
| 032-192 One-use observer issue | review | D scratch Main and settlement | Issue commitments with RecordWait, consume once on proven binding, no progress writes per poll or replay after commit |
| 032-193 Observer admission challenge | review | D trusted observer | Only the complete original transcript from a live issuer can finish one admission to the selected service |
| 032-194 Before without engine | review | D Before driver | Resume and peek without validating history as current on a peer and committed private calls |
| 032-195 Idle without engine | review | D idle driver | End, trim, wake or touch from guarded history without pretending to have an endpoint or carrying a private receipt across polls |
| 032-197 Trusted native dispatch | review | D service and inherited child | Actual preflight, Leave, RecordWait and admitted operations execute once on the selected owner, never replay on failed route |
| 032-198 Prompt and tool history | review | D boundary and renewal | Paid and owed native events use verified history without a fresh claim, launch permission or loss of original debt |
| 032-199 Native CLI route | review | C provider and CLI tests | Nonwaiting native shell events use one checked route through Open, intentional ensure, admission and vote, no double operations |
| 032-200 Slow handoff cuts | review | D Slow and Step | Preserve one accepted handoff through every poll and takeover, including equal timestamps; prove expired dispatch under evidence movement |
| 032-201 Fast envelope | review | D Stop format and output | Admit only a full host-visible report, including reasons and stopped suffix, before settling paid news |
| 032-202 First Stop side evidence | review | D surfaces and Stop facts | Predict policy evidence from frozen Code and Lint plans, with proof against actual post-seed projections |
| 032-203 First Stop projection | review | D hook view and read | Transaction-local decision over original uncommitted consumer, checked Fresh or recorded history without external waits |
| 032-204 First Stop lifecycle | review | D lifecycle, registration and consumer resolution | Original absence, prospective decision, frozen side seed and partial-commit exclusion before binding |
| 032-205 Historical Fast | review | D Fast driver | Reuse policy for registered historical Stops without Git under ownership, invented currency, private wait, re-mark or launch |
| 032-207 Observer transcript | review | D observer binding and progress | Encode original identity, policy, monotonic evidence, handoff and bounded unfinished Slow progress once, with checked restoration after authentication |
| 032-208 Pin native preludes | review | D tag 12 and C provider | Require the selected engine or absence, compare original g and turn before Leave or RecordWait; no side effects on successor |
| 032-209 Guard Open | review | D lifecycle and service | Reject replaced engine or consumer and absent ABA before kept, sweep or registration and in the writer |
| 032-210 No-engine process proof | review | D native fixture | Immediate events through private and peer owners prove durable votes, no false claims and no accidental launch |
| 032-211 Idle selection before ownership | review | D idle observer | A quiet poll needs no lifetime acquisition; all effects still require fresh guarded admission |
| 032-212 Order private entry | review | D launch and private acquisition | Slow issue cannot invalidate Fast during Git, with bounded admission and no lifetime over external waits |
| 032-213 Unbound service waits | review | D service checkout | Cancellable and bounded event-local progress before binding, without carrying an engine book across retirement |
| 032-214 Historical Slow and live resumption | review | D Slow and Step | Decide from guarded recorded facts, retain spent names, take one hold and continue once on verified engine arrival |
| 032-215 Long private pair | review | D inherited event transport | Trusted bounded Slow entry observes cancellation, keeps terminal votes local and does not change ordinary pair bounds |
| 032-216 First Fast on an engine | review | D Fast and immediate effects | Guard initial absence across grace and admit the complete actual answer before a debtless registration can commit |
| 032-217 Private registered Fast | review | D private dispatch | Registered historical Stops reenter after delays without holding lifetime, repeating Leave or changing owners for votes |
| 032-218 Carry checked Open | review | C provider and D tag 11 | Compare original turn or fenced absence, literal inputs and selected engine at real native Opens, including private ownership |
| 032-219 Direct Slow transfer frames | review | D offline scratch codec | Bound original and progress JSON frames, separate malformed material from nonce recognition, leave service routes closed |
| 032-220 Redeem Slow at Ready | review | D observer and service admission | Only confirmed issue consumption yields a challenge, which retains the exact bounded inputs until one checked finish |
| 032-222 Carry one unbound route | review | D scratch native controls | Poll or Cancel before retirement lookup, validate exact transition to the first engine or terminal peer without moving bound controls |
| 032-223 Peer Slow observation | review | D service and hooks | Keep one bounded service table, one RecordWait, issued names and original expiry through peer retirement, then bind once |
| 032-224 Peer Fast reentry | review | D historical Fast | Resume registered peer Stops after delays and Git, keep exact epoch and compare the prior before effects |
| 032-225 Claude native Wait | review | C provider and D private idle | Preserve registration grace, exact turn and waiter lock; quiet selection never takes lifetime and every effect requires guarded admission |
| 032-226 Native Slow caller | review | C provider and D invocation | Send the original Slow once to the selected owner or inherited observer, preserve the first reply and exact vote and cancel routes |
| 032-227 Private Slow observation | review | D private driver | Record once, retain bounded progress without a receipt, recheck cancellation and finish locally or stop at verified first Ready |
| 032-228 Direct engine Slow | review | D live Slow admission | Check original durable turn at one registration-wide write, continue the same policy with no duplicate RecordWait |
| 032-229 Private entry integration | review | D private entry | Serialize each admission with preflight, not the Fast grace, and prove Slow can record before End without invalidating Git |
| 032-230 Peer Wait observation | review | D history idle and first live binding | Poll under the original cutoff, recompare each turn, cancel before claims and bind once on arrival |
| 032-231 First Fast on recorded facts | review | D Fast first and recorded driver | A checked first private or peer Stop waits outside lifetime, guards absence through final admission and pays only the admitted answer |
| 032-232 Private Stop process proof | review | D hook_process | Real native Stops with no service prove exact output, payment and no launch, including a real child and a fork |
| 032-233 Scratch observation messages | review | D internal scratch socket | Deliver the two bounded 219 messages through existing checked clone service infrastructure with one deadline and no fallback |
| 032-234 Compact first answer | review | H registration packing | Recover the demonstrated fitting actions at the one-unit and long-name boundaries without losing a line, reason, path or remedy |
| 032-235 First Fast observation reply | review | D native response and caller tests | Permit only eligible missing main Fast to park for first peer registration, bind its new generation on a terminal history answer, never follow an engine |
| 032-236 Native hook parity gates | review | Rust parity workflow | All explicit native hook and service targets run in both Node orders within bounded separate steps; no user bus or live store required |
| 032-237 Private Git handoff refusal | review | D private entry | Resolve integrated launch/entry.rs:276 Unavailable after the Git barrier and prove both private mutations in order, not a retry |
| 032-238 Service observation dispatch | review | D native and observations | Bind registered peer Fast, Slow and Idle in one checked table, with cancellation before binding and controls after engine arrival |
| 032-239 First historical Fast dispatch | review | D private and peer missing main | Feed 231 from original missing prior and service deadline, no second open, stale adoption, lost action or wait under lifetime |
| 032-240 Receive Slow handoff | review | D transfer and service dispatch | Keep 223 capacity with the checked 220 opening and restore once on the selected owner, never replay on moved owner or malformed finish |
| 032-241 Forward private Slow on arrival | review | D inherited observer | Real private observer forwards a single 233 exchange on first Ready, preserving entry, progress and cancellation |
| 032-242 Waiting Stop process proof | review | D hook_process | Real native Slow with existing engine and after service exit preserves one RecordWait, response, hold, silence and no extra launch |
| 032-243 Idle process proof | review | D hook_process | Real Claude Wait across private, peer and live proves one waiter, wake, votes, timeout and authority checks |
| 032-244 Peer Stop process proof | review | D hook_process | Real Fast and Slow on linked-root service keep the original turn and handoff, notices and refusal of retired votes |
| 032-245 Irreducible host boundary | review | 032 D15 parity research | Specify the exact TypeScript action, visible output and payment when a whole rendered answer cannot fit, and the smallest lossless compatibility path |
| 032-246 Order initial selection behind private writers | review | C Selection and tests | A private Slow issue overlapping Fast selection cannot make the active turn lose its End; launch, teardown, deadline and moved owners still refuse |
| 032-247 Prove the private transfer through real processes | review | D hook_process | Real Slow on a new Ready service spends the original observation once and cannot return to private or reset the clock |
| 032-248 Prove first historical Stop at the CLI | review | D hook_process | Missing main Fast after launch suppression takes one recorded End privately and on the peer, with no second payment |
| 032-249 First Stop host compatibility | review | H registration preview, D first Stop | Preserve complete answers whenever possible, then apply 245 two-stage host display without losing action or repeating registration |
| 032-250 Registered Stop host compatibility | review | D Stop news and fallback | A registered policy-only or held delta preserves TypeScript host cuts, status and original payment on both sides of the host limit |
| 032-251 Prove host output after admission | review | D hook_process | Actual host JSON and store effects match the irreducible TS examples, including broken pipe and omission disclosure |
| 032-252 Attribute peer Fast rejection | review | D peer_fast fixture and targeted proof | Reject stale Fast without a submission from that call even under independent engine writes. Keep the prior, epoch and cancellation assertions |
| 032-253 Registration producer attribution | review | D15 research on real 248 unknown time/load | Verify whether matching results and dev witness identify a unique producing run. Specify the smallest sound recovery and negative controls |
| 032-254 Bind scratch hook failures to their producer | review | D context, states and focused unit tests | Show actual producer facts only while exact shared evidence agrees with verified worktree history, no false frame or earlier-pass inference |
| 032-255 Prove real registration attribution | review | D hook_process history | Distinguish the original record from a linked worktree replacement at the host; preserve exact bytes and effects at limits |
| 032-257 Structure synthetic daemon hook inputs | review | D tests only | Synthetic event builders are readable and do not resemble recorded session logs. All fixture bytes and the private guard stay intact |
| 032-258 Structure shell fixture fields | review | H shell and C tests and hook NOTES | Named schema fields and explicit synthetic examples avoid log-shaped source lines. Prove 114 vectors and exact control inputs unchanged |
| 032-259 Recorded Stop limit proof | review | D recorded_stop, Rust CI 49174388520 Linux | Exact recorded tail, action and payment across 10000 UTF-16 units with host and refusal controls |
| 032-260 Waiter grace on macOS | review | C desk waiter, Rust CI 49174388520 macOS | Real opening through grace, exclusion, vote and cleanup survive the CI schedule |
| 032-261 Isolate post-settlement Slow loss | review | Research, Rust parity 49174388493 | Trace silent required group Stop after Fast handoff, separate the mechanism and demonstrate a focused regression |
| 032-262 Settle before one group dispatch | review | D registration owner and Slow proof, 49174388493 | Preserve one live request across pending terminal publication with original authority and clock, no lost hold or replay |
| 032-263 Live hook pin admission | review | D event entry and lifecycle exclusion, 49174388493 | Competing preflight and Slow Poll acquire requester once without losing the handoff or retrying real Busy |
| 032-264 Isolate immediate private handoffs | review | D lib transfer and private pair fixtures, Rust 49180752114 | Prove cause of WouldBlock, preserve all immediate transitions and assertions in parallel Cargo tests |
| 032-265 Separate fixture preparation from Fast time | review | D private clean history fixture, Rust 49180752114 ARM | Prove ReadTree, original budget after reacquisition and expiry without charging unrelated setup |
| 032-266 Complete private handoff isolation | running (`7ea022e4`) | D lib test fixtures across service and socket, Rust 49184826368 | All immediate lifetime reacquisitions accounted for, exact nonempty tests and real contention preserved under parallel execution |

### rust-parity: TypeScript fixes the Rust port must carry (spec D3, D13)

Each row names a TypeScript behaviour fix that landed in maintenance mode and the cases both implementations must pass. The Rust `ci` commands do not exist yet, so the CLI cases are KNOWN gaps in `test/contracts/binary-gaps.ts` ("ci commands not in Rust yet (spec 032 rust-parity row)"); the row is done when the Rust `ci` port passes them and the gap entries are removed (an UNEXPECTED PASS fails until then).

| Task | Status | Scope | Done when |
|---|---|---|---|
| 032-24 rust-parity for 018-108: `ci export` with more rewritten paths than one command line holds, byte-exact git name matching (0.1.804) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kind `git-names` (7 cases); path lists go to git on stdin, never argv (coordinator `ee5e5c6c`) | the Rust `ci export` reproduces the `git-names` cases |
| 032-25 rust-parity for 018-109: `ci record`'s end-hash child that cannot start rejects once (0.1.804) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kind `end-child-start` (1 case) | the Rust `ci record` reproduces it |
| 032-26 rust-parity for 018-110: `ci record` and `ci export` say when a part is withheld whole (0.1.805) | planned (with the Rust `ci` port) | fixture contract `test/contracts/ci/` kinds `withheld-record` (14) and `withheld-export` (6); CLI parity cases `cli/ci-export-withheld-shard` and `cli/ci-export-withheld-all` (`test/contracts/cli/ci-cases.ts`), both KNOWN Rust gaps | the Rust `ci` commands reproduce the fixture cases, both CLI cases pass byte for byte and their gap entries are gone |
| 032-27 rust-parity for 018-111: `squeal code`'s keeper lists moves with a bounded pathspec list (0.1.806) | planned (with the Rust run-evidence port) | fixture contract `test/contracts/path-bounds/` kind `listing-pathspecs`: pathspecs while they fit 100 paths and 16 KiB (`COMMAND_LINE_PATH_BYTES`, each path's UTF-8 bytes + 1, `src/core/fs/command-line.ts`, spec 018 D44), none past it, names kept by bytes; no CLI case, since `squeal code` prints the same on both sides of the bound (coordinator `ee5e5c6c`) | the Rust keeper reproduces the `listing-pathspecs` cases |
| 032-28 rust-parity for 018-111: pytest's file list on its command line is bounded (0.1.806) | planned (with the Rust pytest port, spec D12 Wave 8) | fixture contract `test/contracts/path-bounds/` kind `pytest-argv`: a tier's batches by `batchSize` and 16 KiB of cwd-relative argv; a file alone past the bound runs alone. Jest's split stays in the Node runner host and has no shared case | the Rust pytest runner reproduces the `pytest-argv` cases |
| 032-56 rust-parity for 005-164: rejected check groups | planned (with the Rust `checks` port) | `test/contracts/cli/`: rejected-only and mixed groups | Rust shows the config problems and effective checks byte for byte and the corresponding binary gaps are removed. |
| 032-57 rust-parity for 011-304: `start` joins a live handoff | planned (Rust daemon lifecycle and launcher) | `test/contracts/start-handoff/cases.json`, TypeScript replay `test/cli/start-handoff.test.ts`, 011 C9 | Replay cleared and retained predecessor records, pre-registration pings, registration during the decision, equal start times and socket replacement. Only the proven predecessor receives stop. No second lock waiter or claim from the successor. The registered successor serves. |
| 032-256 rust-parity for 005-174: rejected Jest runner | planned (with the Rust `checks` port, alongside 032-56) | `test/contracts/cli/` case `checks-rejected-jest`. Shared policy corpus already covers the loader. | Rust prints the same safe top-level `jest` hint, reason, group and effective checks byte for byte. Remove the corresponding binary gap. |
