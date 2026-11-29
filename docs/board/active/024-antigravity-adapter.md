# Open rows: Feature 024: Antigravity adapter

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/024-antigravity-adapter.md`.

## Feature 024: Antigravity adapter

Spec folder `specifications/024-antigravity-adapter/` (stage: shipped and released 2026-11-23 in `0.1.606`, tag `squeal--v0.1.606` at `dcb470ec8`, hub `00589dc`, exact-main CI `45147028917` green; CLI on Linux in v1; `agy plugin install` + `$PLUGIN_DATA` copies; `fullyIdle: false` stays silent). Research: `research/antigravity-hooks-and-plugins.md`, `research/wave-0-checks.md`. Proof: `lessons.md`. Coordinator `795abf3c`.

### Waves 3–4: proof and dogfooding (Wave 3 brief `tasks/wave-3.md`; Wave 4 brief `tasks/wave-4.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 024-10 verify Squeal plugin loading under non-default Squawk Antigravity account profiles (`antigravity acp --gemini-dir <account>`) | proposed (2026-11-23, from `lessons.md` observation 2; awaits human decision) | Research / Squawk integration (`prepareAntigravityAccount` does not symlink `config/plugins`) | Confirmed by experiment on a non-default Squawk account; decided between Squawk symlink change and Squeal install/status guidance |
