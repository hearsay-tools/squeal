# Wave 44: Clarify container `COPY .` / `keyMode: "image-id"` in `policy.md` (S1)

Finding S1 from the independent `0.1.749` blind setup audit (`saas-boilerplate`): even though `setup/SKILL.md:10` says to list a broad `COPY`'s sources in `dockerfileInputs` or take `keyMode: "image-id"`, a setup agent rationalized omitting `COPY .` sources under `"build-content"` because `policy.md:49` states Squeal bind-mounts the worktree at its host path. That bind-mount does **not** cover files baked into the image's `WORKDIR` or generated during `docker build` (such as compiled scripts/renderers invoked at `/app/...`).

---

## Row `005-160` — Clarify bind-mount vs baked-image files for container `keyMode` in `policy.md` (S1)

- **Role:** `/worker` (`claude` `opus` `medium`)
- **Spec:** `docs/specifications/005-agent-adoption/spec.md`, `docs/specifications/027-docker-execution/spec.md`
- **File ownership:**
  - `plugins/claude-code/skills/squeal/references/policy.md`
  - Identical mirrors:
    - `plugins/codex-runtime/skills/squeal/references/policy.md`
    - `plugins/antigravity/skills/squeal/references/policy.md`
    - `plugins/pi/skills/squeal/references/policy.md`
  - `test/harness/setup-skill.test.ts`
  - **Do NOT edit:** `plugins/codex/**` (frozen bridge/seed), `plugins/*/skills/setup/SKILL.md`, `plugins/*/dist/**`, `plugins/codex-runtime/runtime.json`, `src/**`, `docs/**`, `package.json`.

### Requirements

1. In `plugins/claude-code/skills/squeal/references/policy.md` (the `| \`containers\` |` row, line 49), add one clear sentence right after `Each project runs in \`<worktree root>/<cwd>\`, as on the host, whatever the image's \`WORKDIR\`.`:
   - `Bind-mounting the checkout does not cover files baked into the image (for example generated assets or scripts read under the image's \`WORKDIR\`), so when a Dockerfile uses a broad \`COPY .\` use \`keyMode: "image-id"\` unless every copied runtime ingredient is listed in \`dockerfileInputs\`.`
2. Apply the exact same byte-identical edit to the three mirrors (`plugins/codex-runtime/skills/squeal/references/policy.md`, `plugins/antigravity/skills/squeal/references/policy.md`, and `plugins/pi/skills/squeal/references/policy.md`).
3. Add a focused assertion in `test/harness/setup-skill.test.ts` verifying that `policy.md` across all four plugin mirrors (`claude-code`, `codex-runtime`, `antigravity`, `pi`) carries this clarification (`Bind-mounting the checkout does not cover files baked into the image` and `keyMode: "image-id"`).

### Verification

- Do NOT run `pnpm run build` or a full test suite.
- Run `pnpm run lint`, `pnpm run typecheck`, `pnpm run check:private`.
- Run targeted tests via `pnpm exec vitest run`:
  - `test/harness/setup-skill.test.ts`
  - `test/harness/skill.test.ts`
  - `test/harness/antigravity/plugin-schema.test.ts`
  - `test/harness/pi/package.test.ts`
  - `test/harness/codex/packaging/skill-description.test.ts`
- Note: `test/harness/codex/packaging/runtime.test.ts` validates `runtime.json` hashes, which the coordinator refreshes via `pnpm run build` at integration.
