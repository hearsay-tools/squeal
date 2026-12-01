# Research brief: what "squeal code" costs on this host, and what coverage on the remote would cost (row `gate-run-place`, part 2)

Approved by the human on 2026-12-01 (task 8e9f68fe: "Q10 Now: Yes, message and measure"). Two topics, one `/researcher` each, in parallel. Both are read-only on the product. Neither changes `squeal.config.json`: the coverage decision goes back to the human with the numbers.

Background: `research/gate-run-place.md`. In this repository coverage is off since 2026-11-21 (`54a0100a9b`: the daemon's coverage step used about 42% of a busy daemon's main thread in a 20 s profile). With coverage off, `squeal code --base` and `squeal proof` read no stored result and keep none, so every selected test file runs on this machine. The human on when they saw the CPU: "I can not remember, but I think when I saw heavier usage I also saw squeal code, but I am not sure".

## Topic A: which "squeal code" is the heavy one (this host, read-only)

Owns: a new section "Addendum, 2026-12-01: which squeal code" at the end of `research/gate-run-place.md`, and files under `research/probes/gate-run-place/`. Budget: about 45 minutes.

1. **What carries "squeal code" in a process name, title or label on this host**, besides a gate run. From the source: the plain `squeal code` report (the hooks point agents to it with "squeal code lists them"), `squeal code --changed` and `--told`, the daemon's code pass that counts complexity and coverage (its process or thread title, and what `ps`, `top` and the cockpit show for it), and any child the gate or `squeal proof` starts. For each: what a person watching `top` or `squeal ps` would read, and whether it runs tests.
2. **How often each ran, in every repository on this host, since 2026-11-21**: plain `squeal code` (with its flags) and `squeal code --base`, per day, with seconds where a log has them (`logs/cli-*.log` of each repository's `squeal` folder in its Git common directory records slow calls; say what its threshold is). Sources: those logs, the stores opened read-only, and counts from agent session records (counts only: quote no line, name no session and no repository but this one; other repositories are "another repository on this host").
3. **What each costs.** For the plain report and the daemon's code pass: CPU seconds or wall seconds from what the logs, the stores (`store-code.log`, the code store) and the benchmark results (`bench/results/`, the cells for commands and daemon resources) already hold. No new run.
4. **The answer in one paragraph**: is the heavy one the gate, `squeal proof`, the plain report, or the daemon's code pass? If the records cannot tell, say what would (for example, the process list at the moment), and say plainly when the heavy one is not the gate.

Limits: no test run, no `squeal code --base` run, no daemon start, stop or message, no command that wakes the remote. Read-only store connections, short queries. No home paths, host names, session records or other projects' names in the findings (`pnpm run check:private`).

## Topic B: coverage collected on the remote (boat.dev only)

Owns: `research/coverage-remote-cost.md` and `research/probes/coverage-remote-cost/`. Budget: about 3 hours. Every run of a test, a daemon or a gate happens on a boat.dev sandbox (`~/projects/notes/topics/boat-dev.md`; read it first), never on this host.

The question: if this repository turned coverage back on, with coverage collected where the tests run (the remote; `coverage: "remote"` is the default for an entry whose lanes include `edit`, `src/core/runner-host/remote/settings.ts`), then:

1. **What it costs the local daemon**, against coverage off, for the same work: CPU seconds of the daemon's main thread and of the whole daemon, peak and steady memory, and the time from an edit to its result. Work: a clean start with a baseline lookup, then a fixed list of at least 10 edits to source files of different fan-out, the same list in both arms, each arm at least 3 times. Report medians and ranges, and the machine (CPU class by the notes' BogoMIPS rule) beside every number. Say which part of the cost is local whatever the place of the tests (mapping and storing the records: the "coverage step" of `54a0100a9b`) and which part moves to the remote.
2. **What a gate run then reads.** After the remote's runs stored their results with coverage: `squeal code --base` on a branch with one changed function of wide fan-out (the 2026-11-12 case in `research/no-daemon-reuse.md`: `src/core/code/gate/estimate.ts`, 160 files) and one of narrow fan-out. How many selected files are read from the stores and how many run, wall seconds and CPU seconds, against the same run with coverage off. And the second run on the same bytes.
3. **Whether the two machines must match.** The daemon keys with the remote machine's Node, platform and architecture; the gate with its own. Say what the gate reads when they differ, measured if your setup has two kinds.

The remote: this needs a daemon whose runs go to a remote machine. Use a setup that needs none of the human's credentials: a second sandbox, or the same one, reached through a provider the repository's end-to-end tests or benchmark already use (`test/e2e/spec-026*`, `bench/`, spec 026 Part 2 and its providers; spec 029). Never copy `~/.config/squeal/remote.json`, a token or a key from this host to a sandbox. If no such setup exists, stop and say what is missing; then measure the part that needs no remote (coverage on and off with the tests on the same machine, which bounds the local cost from above) and say that it is a bound.

Stop conditions: a correctness failure (a wrong result, a missing record) is reported at once and ends the run. Delete every sandbox you created; list their ids and the cost in the findings.

## Output, both topics

Findings tagged `verified by experiment`, `read in official docs`, `read in source code` or `inferred`. Lead with the numbers a person deciding "coverage back on or not" needs, in plain technical English, then the method. Commit on your branch. Final message: the headline numbers and what could not be measured.
