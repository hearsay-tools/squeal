# 031 boat.dev remote provider: status

Stage: research
Started: 2026-12-09

## Decisions so far

- 2026-12-09, the human (task `652c1707`): asked to start research for implementing a dedicated `boat.dev` remote provider, following the 2026-12-08 verification that boat.dev resolved the slow-disk flush issue across 51 fresh starts (`~/projects/notes/topics/boat-dev.md`, task `692edbcb`).
- 2026-12-09, the coordinator (`652c1707`): opened Spec 031 for Wave 0 research (`research/README.md`, `tasks/wave-0.md`, `docs/board/active/031-boat-remote-provider.md`), with two parallel `/researcher` topics (`boat-api-and-live` and `provider-seam-and-integration`) on the standing researcher model (`claude` `opus` `high`).

## Open questions

- Provider kind name (`"boat"` vs `"boat.dev"`), transport choice (direct REST API vs `boat` CLI), SSH auth/key mechanics, auto-stop TTL vs `idleSleepMinutes`, and slow-disk policy (`onSlowDisk` / `replaceOnSlowDisk`): to be grounded in Wave 0 research and brought to the human with `spec.md`. Owner: coordinator / human.
