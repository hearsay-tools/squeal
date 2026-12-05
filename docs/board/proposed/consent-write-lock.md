# consent-write-lock serialize `squeal setup --allow-container` writes to containers.json

## Triage

| Task | Status | Scope | Done when |
|---|---|---|---|
| consent-write-lock serialize `squeal setup --allow-container` writes to `containers.json` | proposed (coordinator 4cd06d61, 2026-12-05; review `005-agent-adoption/reviews/wave-45.md` S1, plausible, not reproduced) | `src/cli/setup/allow-container.ts` reads `~/.config/squeal/containers.json`, merges and rewrites it with no lock. Two setup runs at once (two repositories, or two targets of one) can each read the old file, and the later write drops the other's entry. Spec 027 D4 notes it as open. Owner: spec 027 (D4). Decision: whether concurrent setup runs are a case to support (a user-config lock around read-merge-write plus atomic replace), or stay documented. | A two-process regression shows both entries kept, or the human drops the row. |
