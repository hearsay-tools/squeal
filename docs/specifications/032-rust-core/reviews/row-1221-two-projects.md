PASS 6b5e1247ef89383cb3784dd25465309de6e80435

# Independent review: a test file in two projects (032-1221)

Scope: one commit on `d317669293` (the source of the published beta.258), five files, `squeal-cli/src/status_wait` with its notes and tests. Blocking findings: 0. Notes: 4. All builds and runs were on GitHub-hosted Ubuntu runners.

The first review of row 1221, at `b9509586aa`, ended as FAIL. Its blocker is the fault below, which the published source `d317669293` shows as well (run [52788285599](https://github.com/hearsay-tools/squeal/actions/runs/52788285599)).

## Invariant, written from the code before the author's words

The daemon names the readers of a source by path, not by project. A project of such a path may be left out of a wait only if a list of its own inputs is there, that list holds for the key this worktree has now, and the source is not in it. A list written by a peer with another key says nothing, so the project stays in.

The commit does this. `walks::readers` puts a file in `listed` only when this worktree wrote the list, or its writer has the same key, and this worktree has a key. `Readers::another_reads` leaves a project out only for a file in `listed`. Before, a missing list counted as "does not read it".

## The fault

`test_files` has one list per project and path for all worktrees. When worktree B publishes the list of one project at another key, worktree A has no list for that project, but still has one for the other. A then dropped the first project, and answered complete, pass, exit 0 with its failing check left out.

## Runs

Run [52792201512](https://github.com/hearsay-tools/squeal/actions/runs/52792201512), six jobs. The job `stable` is red; the reasons are under "Stable".

### 1. The original case at the head: passes

`pair.py`, modes live, peer-stopped, retired and quiet, for two Vitest projects and for Vitest with node:test: 32 of 32 answers about `signal.txt` select 2 files and exit 1. Plain Vitest, or plain node:test in the mixed type, fails in each.

On the published source, run [52789561145](https://github.com/hearsay-tools/squeal/actions/runs/52789561145) gave 1 file, pass, exit 0 in the Vitest type, modes live and peer-stopped. Its modes retired and quiet, and its whole mixed type, were right: in the mixed type both worktrees had the same key for node:test.

### 2. How serious the published fault is

New probe `same.py`: both worktrees have the same two projects of one file. Each project imports a file of its own (`left.mjs`, `right.mjs`), and both read `shared.mjs` (import), `signal.txt` (declared input) and `flag.txt` (read at run time only). `right` fails in A in every case. Wrong means pass, exit 0, without `right`.

| Case, published source | Question about `signal.txt` or `flag.txt` |
| --- | --- |
| (a) A broke `right.mjs`; B, unchanged, starts and asks for the file by name; both of its results are stored, 0 files queued | wrong, both types |
| (b) A broke `right.mjs`; B edits its own `right.mjs`, background run | wrong, both types |
| (c) one result is stored, the other runs: this is (b), where B ran first, A took both passes from the store, and then only `right` ran in each worktree | wrong, both types |
| A and B make the same edit of `signal.txt`, then B edits `right.mjs` | wrong, both types |
| Only A edits `signal.txt`, B edits `right.mjs` before or during A's wait | right, both types (3 waits each during the race) |

In the last case both projects have other keys in B, so B takes both lists, no project is preferred, and both stay in.

The same moments, other questions, published source:

- By the name of the test file: right in every case, 2 files, exit 1.
- By a changed code file, imported by both projects or by one: right in every case. A's import walk is stored per key, and B does not replace it.
- Hook messages: `[right]` is named in all 8 cases with a check (4 per type). In 4 of them (case (a) and the same edit) B had already taken the list of `right`; in the others B took it later.
- `status` without a path still shows the known failure (the original case, run 52789561145).
- The answer is right again once A publishes its lists, for example after its next edit of a file that the test reads (seen in the original case).

What a user must do to meet it: have a test file that runs in two projects, open in two worktrees where a file that only one of the projects uses differs, let the other worktree run that test or take its result from the store, and then ask `squeal status` about a file that both projects read without importing it, not about the test or its code.

So it is a true wrong pass and an ordinary background edit is enough, but only with that project layout and that question. How many repositories have it was not measured.

At the head, all of these questions answer with `right` and exit 1, except `flag.txt` in the mixed type before B does anything (note 2).

### Stable, `ace84ed8f3` (0.1.812)

The original case is right. In the Vitest type, modes peer-stopped and quiet, B ran (exit 0), and A answered 2 files, exit 1. The `peer-stopped` rows show that B had written the list of `right`, which is the state that breaks the beta. In `same.py` stable never dropped a project for `signal.txt`, also with the lists split between A and B.

Why the job is red, none of it this fault:

- Vitest, live: no result. A's daemon was not running yet, so the probe stopped before the question.
- Retired, both types: exit 3, no verdict, because A's daemon was down. The Vitest answer lists 1 file, but claims no pass.
- Mixed, original case: 2 files selected, pass, exit 0. `flag.txt` is not declared, node:test does not record that read, both worktrees have the same key, and B's newer pass replaced A's failure. See note 2.

### 3. Other readers of the shared rows

None drops a project for this reason.

| Reader | Without a list that holds here | Shown by |
| --- | --- | --- |
| `inventory/rows.rs:102` | The writer. It leaves a peer's list only if that peer has the same key, else it takes the list over. This is what moves the list | code, and the owners in the runs |
| `squeal-impact/src/read.rs:91` | Uses the list as stale, or the walk with declared and observed inputs | code, and runs: `signal.txt` names both projects |
| `test_news/attribution.rs:152` with `news/attribution.rs:232` | Names no changed file; the failure is still told | code, and the hook runs |
| `why/extras.rs:175` | No changed imports; the check and its state stay | code, and the `why` output in the runs |
| `context/paths.rs:169` | No changed file beside a failure | code |
| `hook_read/own_proof.rs:204` | Inputs unknown, so it does not prove the news; it holds it back | code |
| `hook_read/owner/durable.rs:95` | `None` for that file; a command denial is not given, a coverage hint not shown | code |
| `context/quiet.rs:181` | Says nothing about uncovered edits | code |
| `status_at/inputs.rs:65` | Only observed and declared inputs; it can miss a "needs" reason, not a project | code |
| `status_wait/wake.rs:95` | Reads every list; only a hint to look again | code |

### 4. Ignored Node-backed groups at the head

`cargo test -p squeal-cli --features squeal-daemon/dev-harness --test cli -- status_wait:: --ignored --test-threads=1` with `SQUEAL_NODE` 26.13.0 and `SQUEAL_PEER_NODE` 22.19.0: 32 passed, 0 failed. Both new tests are among them.

## Notes, none blocking

1. **Proven, one check too many.** After B took the list of `right`, `status --wait left.mjs` selects both projects and exits 1, although only `left` imports that file and passes (all 5 cases, both types). The published source answers `left`, exit 0 here. The author's test expects the new answer. A smaller answer is possible later: A's own import walk at its key is still there and shows that `right` does not import the file, but it does not hold declared or observed inputs, so those need their own check.
2. **Proven, older than this commit.** A file that a node:test file reads at run time and nobody declared is not known as its input. A wait on it leaves that project out, before any second worktree exists, on stable, the published source and the head alike. Declaring the input avoids it. Not judged here.
3. **Exit 3 on stable lists one file** when the daemon is down (above). It claims no pass.
4. **The probe's label "B settled" was reached too early** in the background cases, because B's older pass was still current. The answers that count are those after the owner of the list changed; the owner rows of each case are in the log. This is why one snapshot question in the Vitest case (b) was still right.

## Not tested

- The author's two new tests against the code without the fix. The same probe on both sources is the contrast instead.
- Three or more projects of one file, Jest or pytest as one of the two, and projects with different setup files.
- Coverage on; macOS; the CLI itself on Node 22.19.
- The stable release in the original case with mode live in the Vitest type (no result).
- Hook messages of harnesses other than Claude Code.
- How often users have this layout.
- The plain (not ignored) tests of `squeal-cli`, lint and typecheck at this commit, and the full CI of the candidate.
