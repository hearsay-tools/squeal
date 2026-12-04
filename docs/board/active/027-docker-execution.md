# Open rows: Feature 027: Docker execution

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/027-docker-execution.md`.

## Feature 027: Docker execution

Spec: `specifications/027-docker-execution/spec.md`. Its earlier rows are finished (`board/archived/027-docker-execution.md`).

### Wave 45: 0.1.751 trial follow-ups (the human, 2026-12-04, task 3ea875a0: "Start a new coordinator to address those new rows"; brief `specifications/005-agent-adoption/tasks/wave-45.md`; coordinator 4cd06d61; one candidate)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 027-08 setup can allow a container target, the blocked hint says how, and `{composeProject}` fills `image` (0.1.751 trial items 2 and 4; part of `setup-cli-ux-01751`) | running (approved (the human, 2026-12-04, task 3ea875a0); Wave 45 W4, worker 828255c0, with 005-161; the human chose option A, `squeal setup --allow-container`, 2026-12-04) | (2) The blocked-container note (`unconsentedNote`, `src/core/runner-host/container/consent.ts`) says ``Run `squeal setup` to allow it``, and D4 says setup writes the consent, but nothing calls setup's consent writer (`src/cli/setup/containers.ts` `containerConsentEntry`, `withConsentEntry`): setup has no consent question or flag and `policy.md` says to edit `containers.json` by hand. (4) `{composeProject}` is filled only in `containers.<name>.network`, not `image`, though Compose names built images `<project>-<service>`. D4. | Item 2 as the human decided, with tests; every hint names a way that works; `image` fills `{composeProject}` (a problem when unset, as for `network`), with consent tests; `policy.md` mirrors match. |
