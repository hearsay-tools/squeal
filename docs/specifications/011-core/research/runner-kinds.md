# Runner kinds: one table that says what each runner kind is

Design for card 10 of the architecture review of 2026-11-30 (`architecture-review-2026-11-30.md`, lane B; orchestrator task 8e9f68fe, coordinator task eca68fd1). Rechecked on main at `e853f65bdf` (0.1.680) on 2026-11-30. Terms: `GLOSSARY.md` (Runner kind, Lane, Runner traits); module, interface, seam, adapter, depth as in the `codebase-design` skill. Rows 011-448 to 011-452 and 011-240. Approved: the human, 2026-11-30, task 8e9f68fe ("implement all Strong cards"). Spec 011 C14 owns the adapter contracts; spec 028 owns Jest.

## Problem

Which runner kind owns a project, and what that kind is, is answered by name in many places. Read in source code at `e853f65bdf`, not run:

- Building and hosting name all four kinds: `runner-host/runners.ts:28-117` (`buildAdapter`, a switch), `runner-host/proxy.ts:380-399` (`hostTraits`, a switch), `runner-host/process-host.ts:42,83,120` (one `createHosted*` per kind), `runner-host/protocol.ts:23` `HOST_RUNNERS` and `remote/settings.ts:35` `REMOTE_RUNNERS` (the same four names twice), the container unions (`container/runner.ts:55`, `container-guard.ts:49`), `daemon/{node-test,pytest,jest}-runners.ts` (206, 161 and 161 lines; Jest's is a near copy of pytest's, 102 of 322 lines differ), `daemon.ts:1186-1240,1281-1293` (three set builders, listed twice).
- Policy key to kind, hand-mapped: `scheduler/runner-gate.ts:34-45` (`ADAPTER_RUNNERS`, plus a `JEST` constant), `remote/dormant.ts:53-60` (`runnersUsed`), `remote/daemon-lane.ts:368-373` (`eagerRunner`), `daemon/runner.ts:307-315` (`runsVitest`), `daemon.ts:506,2082-2084`, `daemon/policy-containers.ts:99`, `daemon/policy-checks-settle.ts:60-61`.
- Per project, the kind read from the policy by an if-chain that falls back to Vitest: `scheduler/slow.ts:56-60` (`runnerOf`), `status/standing.ts:440-444` (`runnerLaneOf`), `cli/status-wait-focus.ts:79-95` (`wholeFileReasons`, node:test only), `scheduler/slow-tier.ts:891-896`, `scheduler/deferred-keying.ts:83-85,110-114`, `scheduler/wake-hint.ts:155-159`, `daemon/lifecycle.ts:462-465`, `cli/retry-unlisted.ts:169,190`, `daemon/check-groups.ts:57-66` (`defaultGroups`).
- Display names: `state/header.ts:272-276`, `reach/report.ts:92`, `cli/checks-text.ts:41-45`.

Files with a runner-name literal: 58 in `src/core`, 10 in `src/cli` (the review counted 57 and 10 at 0.1.677). Jest's commits touched 28 files outside `src/runners/jest/`; 39 commits, 19 fixes in the week of 2026-11-23.

### The defect

Spec 028 added Jest to the builders but not to the three policy readers, which fall back to Vitest. Traced in source, not run (row 011-448's pin test runs it):

1. The scheduler runs a Jest file in the lane `jest` (`tiers.ts:148-150`; the composite's lane is the member name, `jest-runners.ts:119`). Status puts it in `vitest` (`standing.ts:440`): a queued Jest file reads as waiting "behind the vitest tier running since ..." (`next-step.ts:416`) when a Vitest tier runs, and the quiet-wait, pool-refused, yield and slow-queued lookups (`standing.ts:187,275,283,291,394`) read Vitest's lane.
2. The daemon gives a Jest file no focused run (its traits leave `focuses` false). The wait does not know: `wholeFileReasons` gives no reason, so `status --wait --check` on a Jest file prints no "runs whole files only" line and sends a focus request the daemon ignores; a wait over Vitest and Jest files waits out the Jest file's whole run.
3. The group match builds `{runner: "vitest"}` for a Jest file (`slow.ts:32`), so a user group `{runner: "vitest", tests: [...]}` selects Jest files, although the code states that no group selects Jest (`runner-gate.ts:28-31`), and a request for a Jest file holds the Vitest runner open under deferred keying (`deferred-keying.ts:83-85`). The reach report labels Jest files "Vitest" (`reach/read.ts:62`).

Other places leave Jest out without reading it as Vitest (the slow tier's per-project runner, `jest[].slow`, wake hints, the lifecycle's observed names, `squeal retry` in a Jest-only repository, the header's "listing runners"). They are product-facing and not this card's defect: proposed row 011-452.

## The module

`src/core/types/runner-kinds.ts`: one table of what each kind is, as data, and three readers. It imports types only and makes no call at module level, so a bundle that does not read it drops it.

```ts
/** A runner kind. Its id is its lane, composite member name, host and remote runner name. */
export type RunnerKind = "vitest" | "node-test" | "pytest" | "jest";
/** A kind whose projects squeal.config.json lists; Vitest's come from its own config. */
export type ListedKind = Exclude<RunnerKind, "vitest">;
/** The kind's squeal.config.json key: the project list of a listed kind. */
export type ConfigKey = "vitest" | "nodeTest" | "pytest" | "jest";

export interface RunnerKindFacts {
  readonly key: ConfigKey;
  /** Whether a check group may name it as `runner` (Jest may not). */
  readonly grouped: boolean;
  /** Its name in Squeal's texts. */
  readonly name: string;
  /** Whether it runs single tests of a file; a test pins it to its traits' `focuses`. */
  readonly focuses: boolean;
}

export const RUNNER_KINDS = {
  vitest:      { key: "vitest",   grouped: true,  name: "Vitest",    focuses: true },
  "node-test": { key: "nodeTest", grouped: true,  name: "node:test", focuses: false },
  pytest:      { key: "pytest",   grouped: true,  name: "pytest",    focuses: true },
  jest:        { key: "jest",     grouped: false, name: "Jest",      focuses: false },
} as const satisfies Record<RunnerKind, RunnerKindFacts>;

export const KINDS = ["vitest", "node-test", "pytest", "jest"] as const;

/** The listed kind whose list names `project`, else Vitest (names are unique, 003 D7). */
export function kindOfProject(policy: ProjectLists, project: string): RunnerKind;
/** The listed kinds with at least one project, in `KINDS` order. Never Vitest: ask `runsVitest`. */
export function listedKinds(policy: ProjectLists): ListedKind[];
/** The projects `kind` lists in `policy`. */
export function projectsOf<K extends ListedKind>(policy: Policy, kind: K): ...;
```

The factories stay in their seams, each as one record keyed by `RunnerKind` or `ListedKind`, so a fifth kind fails to compile in each until it is filled:

- `BUILD` in `runner-host/runners.ts` (the in-host adapter factory and its option mapping, each entry with its own lazy import);
- `TRAITS` in `runner-host/proxy.ts` (the traits factory and its inputs);
- the per-kind parts of one daemon runner-set builder in `daemon/process-runners.ts` (row 011-451).

What stays outside, with the reason:

- `daemon/policy.ts` loaders, `policy-containers.ts`, `CHECK_RUNNERS`: they parse the user's config, whose shape does not change; a test pins `CHECK_RUNNERS` to the kinds with `grouped`.
- The `CheckRunner` type: the user's config vocabulary (`runner` in `checks`). `GroupCheck.runner` and the marked selector's `projects[].runner` widen to `ConfigKey` (row 011-450), so a Jest file can be matched without a user being able to name Jest.
- `dormant-listing.ts` `ineligible`: its reasons are that seam's rule, in its order.
- `keys/environment-descriptor.ts`, `delivery/attribution.ts`, the `runnerName === "vitest"` reads of stored environments (`snapshot.ts:280`, `import-rewalk.ts:180`, `stored-affected.ts:148`): facts of a stored environment, and the descriptor feeds keys.
- `ps/processes.ts` (command-line matching), `code/coverage/runtime.ts`, `cli/setup/*` (setup's own detection), the code gate (`code/gate/*`) and `ci/parts.ts` (Vitest and node:test only, a separate subsystem): out of scope.
- `createHosted*` in `process-host.ts` stay one per kind: only node:test's takes 0.1.680's start signal (`dormant-listing.ts` starts Vitest and node:test only), and a shared one would add an unused option to pytest and Jest.

## Coordinator's calls (repo-local; recorded with the reason)

- **One core data table, factories in seam records** (design A of two, 2026-11-30). Rejected: a `kind.ts` in each runner folder collected by a registry (design B). It puts every runner's `kind.ts` into the Vitest kit files' closures through `daemon/policy.ts` → `slow.ts`, so an edit to `jest/kind.ts` re-runs Vitest kit files (spec 016 goal 8), and adds 5 files for 4 lines of data each. Rejected: factories inside the table. A dynamic `import()` is inlined by esbuild with `bundle: true`, and pytest's and Jest's `traits.ts` import their `run/run.js`, so the CLI readers would load adapters and the table would sit one tree-shake from the Vitest validity bundle (`vitest/adapter.ts` imports `POLICY_FILE` from `daemon/policy.ts`, which reaches `deferred-keying.ts` and `slow.ts`).
- **The table's ids are today's strings.** No key, stored `runnerName`, lane or remote name changes.
- **Move first, then fix.** Rows 011-448 and 011-449 change nothing a user sees and pin today's answers. Where a reader leaves Jest out or reads it as Vitest, it asks the table and then applies a named filter (`// Jest read as Vitest: row 011-450` or `// Jest left out: row 011-452`) a reviewer can search for. Row 011-450 removes the first kind; the human decides row 011-452.
- **The fix covers the three readers and what they feed.** A `runner: "vitest"` group no longer selects a Jest file; `slow.include` globs still mark it slow (they match on the path, `check-groups.ts:172-177`). A group that selected only Jest files now gets the existing "selects no check" problem line (`check-groups.ts:231-235`): the release note names it.
- **Row 011-240 is the human's row as written, with one change.** Jest's copy joins (`jest/run/run.ts:166-304`, its grace in `jest/run/warm.ts:21-22`); Jest keeps its own completion rule (the events file read up to the byte offset taken before the SIGTERM), through a hook the pool calls before it signals a unit. If `key-format.test.ts` refuses the node:test and pytest moves for lines no validity case runs, the worker adds validity cases that stop a run mid-file (one per runner, in `test/keys/validity/cases/adapter/`): which files a cut run keeps is what those cases exist to cover, so this is coverage the suite lacks, not a permit (this replaces the row's "no case is added only to permit it", coordinator 04a258b0's call of 2026-10-26). No adapter version or `KEY_FORMAT_VERSION` moves. Jest has no validity component, so its move changes no key.

## Tests

- New, at the table's interface: `test/runners/kinds.test.ts`: each kind's `name` against its `describe.ts`; `focuses` against its traits' `focuses`; `KINDS` against the record's keys; `CHECK_RUNNERS` against the grouped keys; `kindOfProject`, `listedKinds`, `projectsOf` over a policy with all four kinds.
- New, the defect: `test/status/jest-readers.test.ts`: what `slow.ts` `runnerOf`, the group view's owner of a Jest file under a `runner: "vitest"` group, `wholeFileReasons`, and status's lane for a Jest project answer. Row 011-448 pins today's answers; row 011-450 flips them.
- Stay, as proof nothing moved: `test/runners/boundaries.test.ts`, `test/keys/key-format.test.ts`, `test/runner-host/**`, `test/daemon/runner-traits*.test.ts`, `test/daemon/dormant-listing*.test.ts`, the remote and container suites, `test/scheduler/group-lanes*.test.ts`.
- Deleted: none in this card. Row 011-451 lists the runner-set tests that repeat per kind for a later quality row.

## Rows

| Row | What | First edit |
|---|---|---|
| 011-448 | The table; the builders, the host, the proxy, the runner gate, the remote and the daemon's kind lists ask it (`runner-gate.ts`, `remote/dormant.ts`, `remote/daemon-lane.ts` land here, before lane A's card 5 and card 1 read them); the pin test of today's Jest answers. No behaviour change. | `src/core/types/runner-kinds.ts` |
| 011-449 | The readers and lists ask the table, with named filters for today's Jest answers. No behaviour change. | `status/standing.ts` `runnerLaneOf` |
| 011-450 | The defect: the three readers read Jest as Jest. | delete the `row 011-450` filters |
| 011-451 | One daemon runner-set builder over the listed kinds; the three `*-runners.ts` keep only their parts. No behaviour change. | `daemon/process-runners.ts` |
| 011-240 | One process pool for node:test, pytest and Jest. No behaviour change. | `src/runners/process/pool.ts` |
| 011-452 | proposed: the lists that leave Jest out. | |

Waves: 011-448 with 011-240 (disjoint: core and runner-host, `src/runners/`), landed early for lane A; then 011-449 with 011-451 (disjoint: readers, daemon builders); then 011-450.

## Counts that must move

| Count | Before (`e853f65bdf`) | Target |
|---|---|---|
| files that read a project list by its policy key to tell a kind, outside the table, the config parsers (`daemon/policy*.ts`), `dormant-listing.ts`, `snapshot.ts` and the out-of-scope files above: `cli/retry-unlisted.ts`, `cli/status-wait-focus.ts`, `cli/warmup.ts`, `daemon/check-groups.ts`, `daemon.ts`, `daemon/lifecycle.ts`, `daemon/runner.ts`, `remote/dormant.ts`, `scheduler/deferred-keying.ts`, `scheduler/slow.ts`, `scheduler/slow-tier.ts`, `scheduler/wake-hint.ts`, `slow/classify.ts`, `state/header.ts`, `state/slow.ts`, `status/standing.ts` | 16 | 0 |
| hand-written four-kind name lists (`HOST_RUNNERS`, `REMOTE_RUNNERS`, the container unions, `ADAPTER_RUNNERS`) | 5 | 1 (`KINDS`) |
| switches over the kind in `runners.ts` and `proxy.ts` | 2 | 0 (two exhaustive records) |
| readers that answer Vitest for a Jest project | 3 | 0 |
| lines in `daemon/{node-test,pytest,jest}-runners.ts` | 528 | under 300 with `process-runners.ts` |
| `KILL_GRACE_MS` definitions; `stopAll` in the three `run.ts` | 3; 3 | 1; 0 |
| files under `src/core` and `src/cli` with a runner-name literal | 58 and 10 | measured after; no target (the stays above keep theirs) |
