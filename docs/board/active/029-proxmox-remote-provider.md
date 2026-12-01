# Open rows: Feature 029: Proxmox remote provider

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/029-proxmox-remote-provider.md`.

## Feature 029: Proxmox remote provider

Spec folder `specifications/029-proxmox-remote-provider/` (stage: shipped; finished rows in `docs/board/archived/029-proxmox-remote-provider.md`). Row 029-10 reopens this file for a test-only repair; coordinator `f005c24a`.

### Wave 4: the SSH wait's timing tests (`tasks/wave-4.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 029-10 (was Triage `ci-46665727218`) `bootstrap-ssh-ready.test.ts` (spec 029, review 0.1.698 B3) fails on a loaded CI runner | approved (orchestrator 8e9f68fe, 2026-12-01: test-only repair) | Two sibling tests of one file, each on the job "Node 22 (6/6)", each once, neither on a commit that touches the file or `src/core/runner-host/`: main CI 46665727218 on `5c52d801ef` (a benchmark docs commit), "consumes its full budget instead of rejecting early when the first pause exceeds deadlineMs (review 0.1.698 B3)", `AssertionError: expected 1 to be greater than 1`, after 387 ms; candidate CI 46664137543 attempt 1 on `341275cb77` (row 020-78: `src/cli/checks-text.ts` and a revert under `src/core/code/gate/`), "observes readiness late in a deadline shorter than the first pause (review 0.1.698 B3)", after 609 ms. Attempt 2 of the candidate's job passed, and the file passes on this host (6 of 6). Both tests count attempts against a real clock inside a deadline of a few hundred milliseconds, so a runner that stalls for that long gets one attempt where the test expects two. Not reproduced on purpose. Owner: spec 029 (the provider's bootstrap wait). | The tests of `test/runner-host/remote/providers/bootstrap-ssh-ready.test.ts` that count attempts or compare times inside a deadline read a clock and pauses the test controls, so no real waiting decides an attempt count or the late-readiness moment; with the review 0.1.698 B3 clamp reverted, "observes readiness late" and "consumes its full budget" still fail; nothing a user or agent sees changes. |
