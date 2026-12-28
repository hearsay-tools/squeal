# Independent row 032-1076 probes

Candidate `d8b11f3e01a220b04ebb304a6d4e07456f47a51d`, base
`00878f54a5175dcb77517b87057e75b0b67608be`. No counted run has happened
when this script is first submitted to the coordinator.

`probe.py` uses a generated Git repository, 420 Vitest files and a private HOME
for each binary and shard. Exactly 210 files import one helper through two
intermediaries. The helper has its own namesake test. Another 2,100 tracked
files cross the production parallel-listing threshold. The Vitest load hook
adds 15 ms per test module to expose listing and edit windows; it does not
change assertions. A plain Vitest run must first pass all 420 files. Helper
modes 1, 2 and 3 fail three different named tests each; the intermediary
offset replaces that with three others. Ten tests create and import a module
in a new temporary directory on every run, two among the helper readers.

Case A plans 20 shards per binary, 10 rounds per shard: 200 rounds for base and
200 for head. Every round has a helper edit, a seeded delay between 0 and 6 s,
and a second change. Nine kinds cycle: original text, another helper edit,
intermediary import edit, added test, deleted test, renamed test, forced branch
switch in the disposable repository, two successive further edits, and a
second worktree sharing results. The branch switch moves HEAD to a second
commit with another helper mode and an added test. Six shards use the default
isolate, coverage, tier and worker settings; fourteen use the explicit
controlled settings. The groups are reported separately. Plain Vitest runs
with `--no-isolate --maxWorkers=2` on the final files and on
the fix. Status is sampled about every 100 ms, including directory waits of
1 ms. The directory selection does not request missing runs. Hooks use
PostToolUse, PostToolBatch and Stop beside those reads. Raw snapshots, hook
packets, file hashes, timings and runner JSON are retained. Snapshots contain
revision and counts; current names and verdicts are recorded only when their
set changes. Full JSON is retained only for wrong-current evidence, using a
bounded pending ring until the plain oracle returns. Wrong-current rows
include the age since the edit. The base is measured in the same way. Reads crossing an
edit boundary are excluded from wrong-current comparisons.

Case B plans 8 shards per binary, 5 rounds per shard: 40 rounds for base and
40 for head. Each waits for a witnessed open listing, chooses a seeded delay
across the whole listing duration measured by its pilot, and sends SIGKILL
only to the exact supplied release binary whose argv
names this scratch Git common directory. `start` and the normal hooks resume
work. No further edit occurs before comparison with plain Vitest. An attempt
without an observed listing window is recorded as incomplete, never counted
as a crash round. The kill row says whether the listing remained open and
whether the helper own test had already been told. Pre-kill observations
remain available to reject attempts
whose actual window was outside the requested boundary.

Case C (`mutations.py`) has one mutation for each of the eight product commits.
It requires the named test to pass unchanged and then fail by assertion.
Compilation errors, timeouts, skipped tests and zero matching tests do not
kill a mutant. Changes are made only in the CI checkout and restored exactly.

The probe workflow temporarily replaces `.github/workflows/rust-parity.yml`
on the review branch only, because that existing workflow can be dispatched
against a branch. Its `build` stage builds each exact binary with `--release`
in jobs bounded to 30 minutes. Later stages reuse those artifacts by run ID.
The `pilot` stage runs one A default, one A controlled and one B shard per
version, plus the first mutation. Raw pilot rows must be read before `count`. At most
40 case jobs run simultaneously. Test jobs have a ten-minute bound and use
`set +e`. A driver stops starting new rounds after 510 seconds. Its JSON reports
planned, attempted and completed counts separately. Missing rounds need a
later explicitly reported shard; they are never filled with constant results.
Source and runtime SHAs are recorded. The temporary workflow is not a product
change and must not be integrated into the candidate.

Notification interpretation needs the raw packet chronology, not just totals:
an edit reverted before a test ended need not have a failure notification,
and two different observed failures may legitimately have two messages.
`told` counts every FAIL/PASS check line carrying a unique `probe-NNN` name;
the findings will compare stable failure and recovery episodes individually.

Limits of this first probe: no macOS, remote execution, low descriptor limit,
unreadable directory, simulated processor count above 32, rollback or real
used-store upgrade. Source review and targeted checks must report those
separately. Each settle gets 120 seconds; a timeout records every missing
name and its state as a result, not a setup failure. Sentence checks pair
each hook packet with the nearest status before and after it: absent while
open news is told, present with nothing open, or N exceeding what is open.
The base has no sentence. Timing includes probe load delay and does not stand for a product
benchmark. A pending benchmark remains pending.
