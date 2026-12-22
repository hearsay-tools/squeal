# Issue 382: temporary source modules interrupt a checkpoint

Date: 2026-12-22. Owner: 011 Core. Issue: [#382](https://github.com/hearsay-tools/squeal/issues/382).

## Verdict

**Reproduced**, with unmodified Squeal **0.1.812** on Node **24.22.1**, in a disposable boat.dev sandbox. A two-file node:test fixture created, read and removed an unignored `src/.tmp-*/part.mjs` during `squeal warmup`. Warmup exited **3**, reporting a newer revision; immediately afterward status reported revision **2**, `dirty: false`, and Git status was clean. This reproduces the interruption, not the reporter's entire 676-file run or a claim that every possible retry must fail.

## Questions and evidence

| Question | Answer and evidence |
| --- | --- |
| Does the host-load rule allow a live reproduction? | **Verified by experiment:** local `/proc/loadavg` was `1.87 1.43 1.66`; `getconf _NPROCESSORS_ONLN` returned `16`. The parent first observed `2.26` on 16 CPUs. Both one-minute values were below CPU count. Isolation ran on boat.dev, not this host. Sandbox load immediately before warmup was `0.08 0.06 0.01` on 4 CPUs. |
| Does the reported interruption occur without the reporter's local Vitest-detection edit? | **Verified by experiment:** yes, on the copied, unmodified 0.1.812 runtime. The fixture has no Vite config and only node:test projects. |
| Was the original content restored? | **Verified by experiment:** after warmup returned, `status --json` reported `revision: 2`, `dirty: false`, and `git status --short` printed nothing. No external edit was made during the run. |
| Does this violate the existing checkpoint contract? | **Read in source code/specification:** 005 D1 explicitly requires exit 3 for a revision recorded after the checkpoint's. `src/cli/run.ts` prints that reason. 011 C2 assigns revisions to changed path hashes, and C4 describes checkpoint scheduling. The reproduced behavior follows that conservative rule. Whether content restoration should permit continuing a checkpoint is a human policy decision, not an already approved exception. |
| Is the fallback advice appropriate? | **Verified by experiment:** the node:test-only fixture still received `run squeal warmup again, or npx vitest run`. This is a secondary CLI-text concern under 005 D3/D6. |

## Exact commands and fixture

The preserved [throwaway probe](probes/issue-382/probe.sh) contains the complete fixture and every sandbox-side command. It initializes its own Git repository, sets `baseline.onStart` to `lookup-only`, declares one node:test project, and commits the fixture before validation. Its temporary module lasts one second, exceeding the normal debounce window; another test file stays open for five seconds. These timings make the condition observable rather than reproducing the reporter's exact 144 ms interval.

Commands run from the project checkout (the runtime source is the installed plugin's version directory):

```sh
cat /proc/loadavg
getconf _NPROCESSORS_ONLN
squeal --version # installed launcher returned 0.1.812
boat new --no-env --ttl 900 --json
boat push bx_nmxc7wyy <installed-plugin-data>/versions/0.1.812 --to ~/runtime --json
boat ssh bx_nmxc7wyy -- 'node --version; ls ~/runtime/dist/cli; cat /proc/loadavg; getconf _NPROCESSORS_ONLN'
boat push bx_nmxc7wyy docs/specifications/011-core/research/probes/issue-382 --to ~/probe --json
boat ssh bx_nmxc7wyy -- 'timeout 90 bash ~/probe/probe.sh'
boat delete bx_nmxc7wyy --yes --json
```

Sandbox home paths above are displayed as `~`; the executed commands used their expanded form. The preserved script uses `$HOME` for portability.

`<installed-plugin-data>` denotes the local plugin installation, rather than a portable command argument. The local version command used that installation's absolute launcher; the probe invokes the copied runtime directly. No credentials were forwarded (`--no-env`). Runtime upload copied 66 files, 17,533,254 bytes. The probe script stopped its daemon before sandbox deletion was requested.

Selected output:

```text
0.1.812
0.08 0.06 0.01 1/386 7704
4
squeal warmup: 0 of 2 test files done
Checkpoint 3587b1b7-0059-4ba9-9687-4174c01ddc31 has no verdict: revision 1 was recorded after the checkpoint's revision 0
Checkpoint 3587b1b7-0059-4ba9-9687-4174c01ddc31 started at revision 0: 2 test files to run, 0 already current
squeal warmup: no verdict, so some test files may still lack a result; run squeal warmup again, or npx vitest run.
WARMUP_EXIT=3
```

The next JSON status included `revision: 2`, `commit.dirty: false`, `fullSuite.atCurrentRevision: false`, `fullSuite.lastCompletedRevision: null`, two running test files and a checkpoint started at revision 0. Thus the CLI waiter had no verdict while daemon work remained in progress; the experiment does not establish that the internal checkpoint was already abandoned. The script then stopped the daemon. The trailing `git status --short` output was empty.

## Recommendation and open decision

**Inferred:** preserve #382 as a distinct proposed triage item linked to #240. #240 concerns ignored paths; this probe uses an unignored source path, so merely restoring ignore handling would not cover it. Ask the human whether to authorize a checkpoint-provenance design for run-created temporary inputs or content-restored revisions, while retaining honest unknown/stale results for real edits. Do not select either suggested implementation here. Determine how persistent writes, changes read by other tests, and restoration across multiple revisions affect provenance before any product change. Existing holds are unchanged.

Sources: issue #382; 005 Agent adoption D1/D3/D6; 011 Core C2/C4; `src/cli/run.ts`; the preserved probe above. Findings concern version 0.1.812 only. No repository full suite was run.
