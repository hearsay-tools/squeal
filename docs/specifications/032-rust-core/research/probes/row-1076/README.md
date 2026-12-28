# Independent row 032-1076 probes

Candidate `d8b11f3e01a220b04ebb304a6d4e07456f47a51d`, base
`00878f54a5175dcb77517b87057e75b0b67608be`. No counted run has happened
when this script is first submitted to the coordinator.

`probe.py` uses a generated Git repository and a private HOME per binary and
shard. Fast/default shards have 420 Vitest files, 210 behind one helper through
two intermediaries. Slow shards have 600 files, 400 behind the helper, safely
above the production first-part threshold of 200. Three controlled shards
have 400 files and respectively 199, 200 and 201 helper readers. The helper
has its own namesake test. Another 2,100 tracked files cross the production
parallel-listing threshold. A fixture plugin delays test-module loads under
`runner-host` (15 ms fast, 300 ms slow); assertions and plain Vitest are
unchanged. A plain Vitest run must first pass every generated file. Helper
modes 1, 2 and 3 fail three different named tests each; the intermediary
offset replaces that with three others. Ten tests create and import a module
in a new temporary directory on every run, two among the helper readers.

Case A plans 60 shards per binary: 18 default-setting shards of three rounds
and 42 controlled-setting shards of four rounds, 222 planned per version.
The target remains at least 200 completed rounds per version. The first pilot
showed the existing 120-second catch-up hold, so ten rounds do not fit a
ten-minute job. Every round has a helper edit, a seeded delay between 0 and 6 s,
and a second change. Nine kinds cycle: original text, another helper edit,
intermediary import edit, added test, deleted test, renamed test, forced branch
switch in the disposable repository, two successive further edits, and a
second worktree sharing results. The branch switch moves HEAD to a second
commit with another helper mode and an added test. Eighteen shards use the default
isolate, coverage, tier and worker settings; forty-two use the explicit
controlled settings, half with the slower fixture. The groups are reported
separately. Slow controlled shards use an edit tier of one to expose the
namesake result before its peers are listed. Plain Vitest runs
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

Case B plans 20 shards per binary, two rounds per shard: 24 helper edits in
the slower fixture and 16 real branch switches. Each chooses a seeded delay
from zero to the pilot listing duration plus one second, and sends SIGKILL
only to the exact supplied release binary whose argv
names this scratch Git common directory. `start` and the normal hooks resume
work. No further edit occurs before comparison with plain Vitest. Each kill
counts even if the last status said the listing had ended. The kill row keeps
that last status, its age, whether the own test was current or already told,
and how many files remained open. Report the states separately; if fewer
than 15 head kills have an open listing, add rounds.

A replacement listing is open when `runnerPartPending` is true or
`testFilesListed` is false. The former explicitly means the current revision
is ahead of the applied runner part (`src/core/types/status.ts`). The first
pilot watched only the latter and correctly recorded zero qualifying kills.
Both fields, the current revision and `refinedRevision` are now retained.
Resets and fixes restore exact baseline bytes, allowing honest cached reuse
instead of introducing an unrelated comment edit before each round.

Case C (`mutations.py`) has one mutation for each of the eight product commits.
It requires the named test to pass unchanged and then fail by assertion.
Compilation errors, timeouts, skipped tests and zero matching tests do not
kill a mutant. Changes are made only in the CI checkout and restored exactly.
The first mutations for 5161737014 and eb60dd6fad survived their named tests;
retain those results. Further mutants respectively remove the permission to
start a first part beside cut runs, and make all outside modules request a
listing. Their new results are separate evidence, not replacements.

The probe workflow temporarily replaces `.github/workflows/rust-parity.yml`
on the review branch only, because that existing workflow can be dispatched
against a branch. Its `build` stage builds each exact binary with `--release`
in jobs bounded to 30 minutes. Later stages reuse those artifacts by run ID.
The `pilot` stage runs A defaults, A controlled, B helper and B branch per
version. The focused `window` stage holds a first helper edit for six seconds
to witness the own-test result while the rest is unlisted; counted A delays
remain random from zero to six seconds. Raw pilot rows must be read before
`count`. At most 38 case jobs run simultaneously, leaving room for the two
timing jobs. Test jobs have a ten-minute bound and use
`set +e`. A driver stops starting new rounds after 510 seconds. Its JSON reports
planned, attempted and completed counts separately. Missing rounds need a
later explicitly reported shard; they are never filled with constant results.
Source and runtime SHAs are recorded. The temporary workflow is not a product
change and must not be integrated into the candidate.

`performance.py` implements the parent's additional timing request: two jobs,
one with 60 Vitest files and one with 400, both binaries sequentially on each
machine, opposite version order between jobs. All settings are default and no
artificial load delay is present. For each binary, 30 edits of a module read by
one test and 30 edits of a module read by twenty tests are spaced ten seconds
apart. The plain runner checks baseline, both failing inputs and final files.
Actual status and hook responses determine first-readable and first-told
latencies; missing observations remain null. These jobs need twenty minutes
plus setup, and have a thirty-minute limit. Report medians and maxima by
version, size and reader count, including every missing observation.

Notification interpretation needs the raw packet chronology, not just totals:
an edit reverted before a test ended need not have a failure notification,
and two different observed failures may legitimately have two messages.
`told` counts every FAIL/PASS check line carrying a unique `probe-NNN` name;
the findings will compare stable failure and recovery episodes individually.

Limits of this first probe: no macOS, remote execution, low descriptor limit,
unreadable directory, simulated processor count above 32, rollback or real
used-store upgrade. Source review and targeted checks must report those
separately. Each settle gets 180 seconds (the background catch-up pause is 120 seconds); a timeout records every missing
name and its state as a result, not a setup failure. Sentence checks pair
each hook packet with the nearest status before and after it: absent while
open news is told, present with nothing open, or N exceeding what is open.
The base has no sentence. Timing includes probe load delay and does not stand for a product
benchmark. A pending benchmark remains pending.

The parent approved a fixture-only 5 ms delay in Vite test-file graph lookups,
only in the runner host. Cached transforms otherwise bypass the load hook.
Of the 33 wide A shards, 17 use this delay and 16 keep the natural window
with second changes drawn from 0.2 to 1.8 seconds. Default-setting and fast
boundary shards retain the zero-to-six-second distribution. All 24 helper
crash rounds per version use delayed lookups; the 16 branch-switch rounds
use the faster fixture. The extra 12 wide A shards allow for job-budget
shortfalls: 270 A rounds per version are planned; actual completed counts
are the evidence. The 80-module shared-chain pilot is retained as a failed
attempt to lengthen the window; counted fixtures use no extra chain.
