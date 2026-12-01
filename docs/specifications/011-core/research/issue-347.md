# Issue 347: repeated manual browser notes

2026-12-02. Recommendation: retain #347 as a delivery-noise proposal, with the
unchanged prompt/tool repetition still unproved and the session-edit restriction
requiring a product decision. Keep the lint half with #284.

## Scope and verdict

Reporter: [#347](https://github.com/hearsay-tools/squeal/issues/347), Claude Code
plugin 0.1.733. Examined and probed: Squeal 0.1.734 at
`2567c21b8551c9f51ac0029c4d677beca2699917`, Node `v26.13.0`.
`git diff squeal--v0.1.733..HEAD -- src/core/delivery` and the narrower diff
below were empty. The examined delivery mechanism is unchanged from the
reported release.

**Reproduction verdict:** the original Claude Code session's repetition across
all four hooks was **not reproduced**. A dependency-free synthetic probe of the
production group row and formatter reproduced the exact browser line and
confirmed that ordinary row deduplication suppresses unchanged reads. No actual
hook executable, Claude session, daemon, browser suite, or full suite ran.
No product edits or dependency installation were needed. A real reproduction
would require an isolated configured store/session with hook lifecycle and
delivery acknowledgements; that setup was left outside this bounded source
investigation rather than invoking the reporter's expensive browser checks.

Load before investigation: one-minute `1.24`, 16 online CPUs. Rechecked before
the probe: `2.10`, below 16. The probe completed in under one second. It loads a
few production modules, uses a synthetic meta store and starts no subprocesses.

| Question | Answer and evidence |
| --- | --- |
| Is an unchanged manual group always new information? | **Verified by experiment, 0.1.734:** no; twelve row checks after registration return `null`. A revision-only change also returns `null`. |
| Can the reported wording repeat without group changes? | **Verified by experiment, 0.1.734:** calling the unfiltered production group formatter twice returns the same line. **Read in source code, 0.1.734:** full registration/Stop headers select that formatter without the changed-group filter. |
| Is the exact all-hooks defect proved? | **Not determined:** neither the reporter's store nor its hook delivery lifecycle was replayed. A synthetic cleared told slot causes another change, but does not establish that the real slot was cleared. |
| Does delivery already require this session's own edits to reach the group? | **Read in source code, 0.1.734:** the group-row change function compares group kinds; it does not inspect session edit attribution or HEAD movement. |
| What does existing coverage show? | **Read in source code, 0.1.734:** `test/delivery/group-told.test.ts` checks once-per-kind delivery and ignores count-only changes, using a Stop group. These tests were read, not run; they do not prove the reported manual-group/fast-forward case. |

## Mechanism and limits

**Read in source code, 0.1.734.**
`src/core/delivery/slow-told.ts:82` classifies groups as `current`, `waiting`,
`queued`, or `not run`; `groupTiersToldRow` stores the name/kind pairs per
consumer. Its `changed` function compares only those pairs. The row is seeded
at registration, written when a changed header is told or at Stop, and cleared
at session end. Consequently the requested "once per revision" is not the
existing rule: a revision advance alone does not resend a note, while two
meaningful kind changes within one revision can be distinct information.

**Verified by experiment, 0.1.734.** Changing the synthetic group from 114 not
run to 107 current and 7 pending produces `['browser']` once, then `null`.
Artificially clearing its told slot makes the unchanged group new again.
This is a diagnostic possibility, not a diagnosis of the reporter's session.

**Read in source code, 0.1.734.** `src/core/delivery/header.ts:319`
(`headerParts`) prints all noncurrent groups for `form === 'full'`; the news
form prints only `groupTiersChanged`. `src/harness/shared/stop.ts:328` requests
the full form. `src/core/delivery/delivery.ts:345` decides whether to speak
from test/code/lint/news facts before `tellHeader` adds changed-group parts.
Thus a group line accompanying another Stop reason need not be new, and a
repeated lint signal could keep making Stop speak. This does not explain an
unchanged browser **title** at every ordinary tool/prompt boundary: those use
the changed-group filter and need investigation of the consumer, stored row,
registration and delivery commit. The lint connection remains **inferred,
0.1.734**, not experimentally established.

**Read in source code, 0.1.734.** `src/core/state/group-text.ts:28` takes the
whole header and optional group names, not session edits. It preserves the
full manual-group information for status. A new restriction to session-owned
affected files, including fast-forward exclusion, is a behavior change beyond
repairing a lost deduplication mark.

Relevant contracts: 011 **C5** (consumer delivery views), **C6** (full queried
status), **C8** (registration, tool boundaries and Stop news); 019 **D1**
(manual groups never start themselves), **D6** (group lines and check commands).
The vision's "push transitions, pull state" supports reducing these repeated
hook notes without removing honest manual-group state from `squeal status`.

## Commands and actual results

Run from the repository root unless a path says otherwise:

```sh
gh issue view 347 --repo hearsay-tools/squeal --json title,body,url,comments
git rev-parse HEAD
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
node --version
~/.codex/plugins/data/squeal-hearsay/bin/squeal checks
git diff squeal--v0.1.733..HEAD -- src/core/delivery
git diff squeal--v0.1.733..HEAD -- src/core/state/group-text.ts src/core/delivery/slow-told.ts src/core/delivery/header.ts
node docs/specifications/011-core/research/probes/issue-347/probe.mjs
```

`checks` reported CLI 0.1.734, the default edit-triggered test check, zero listed
files at that read, and exclusions for typecheck, build and `test/e2e/**`.
The standalone probe is outside those checks. Both diffs printed nothing.
The final probe exited 0:

```text
12 unchanged row checks after registration: [null,null,null,null,null,null,null,null,null,null,null,null]
revision-only change: no group change
not run -> waiting: browser once, then null
unfiltered group formatter repeats: browser: 114 test files; 114 not run at revision 13. Squeal has not queued them; `squeal run browser --wait 60000` runs them now and waits for their results.
cleared told slot: browser appears again (synthetic condition only)
```

The first probe attempt exited 1 because its synthetic group omitted `after`;
adding `after: []` and `activity: null` corrected the fixture. The probe passed
again after moving it to its final path. This was a fixture error, not a
Squeal regression. No repository test result is claimed by this probe.

## Next evidence and decision

Record one consumer's `groupTiersTold` slot before and after each unchanged
prompt/tool hook, its registration/end events and delivery commit outcome.
That would distinguish missing/reset state from genuine kind changes or
re-registration. Keep session restarts separate from repeats within one
session. Then decide whether hook group advice should depend on session-owned
affected files and whether full Stop headers should retain it when unchanged.
The exact once-per-revision ceiling should preserve meaningful requested-run
and recovery information rather than obscure it.

Sources: [issue](https://github.com/hearsay-tools/squeal/issues/347), source and
test paths above at the named commit, [probe](probes/issue-347/probe.mjs),
[probe instructions](probes/issue-347/README.md), [core spec](../spec.md),
[trigger spec](../../019-run-triggers/spec.md).
