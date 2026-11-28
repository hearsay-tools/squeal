# Issue 326: contributor bootstrap

Date: 2026-11-28. Issue: [#326](https://github.com/hearsay-tools/squeal/issues/326).
Examined Squeal **0.1.669**, commit `0885bd20a637c8e0fb0fea14a8c4eac074030cdb`.

The missing bootstrap command and contributor documentation reproduce. The claimed fresh-sandbox pytest failure or skip was **not reproduced, because** this worktree already has dependencies and a fresh environment would require provisioning beyond this lightweight probe. No install, test suite or build ran.

## Method and evidence

At the start, `cat /proc/loadavg` returned `7.70 3.68 2.90`; `getconf _NPROCESSORS_ONLN` returned `16`. The one-minute load was below the CPU count. The experiment therefore proceeded and took under a minute. No throwaway fixture was needed: the existing package manifest was sufficient.

Exact commands for the live command probe:

```sh
git rev-parse HEAD
node -p 'JSON.stringify({version:require("./package.json").version,packageManager:require("./package.json").packageManager,scripts:require("./package.json").scripts},null,2)'
pnpm run bootstrap
```

**Verified by experiment, 0.1.669:** `pnpm run bootstrap` exited 1 with `ERR_PNPM_NO_SCRIPT`, `Missing script: bootstrap`. The manifest pins `pnpm@12.15.0` and defines `lint`, `typecheck`, `build` and `test`, but no `bootstrap`.

Exact source-inspection commands:

```sh
rg -n '^#|bootstrap|pnpm install|uv|Contribut|Development|lint|typecheck' README.md CLAUDE.md
rg -n 'uv python|fillInstalls|setup-uv|e2e/install' .github/workflows/ci.yml
sed -n '1,100p' test/helpers/pytest-env.ts
sed -n '90,110p' test/e2e/install.ts
sed -n '230,242p' test/e2e/install.ts
cat CLAUDE.md
```

| Question | Finding at 0.1.669 |
| --- | --- |
| Does README explain contributor setup? | **Read in source code:** `README.md` documents installation and product/CI use, but has no Contributing or Development section, bootstrap command, or contributor verification command list. |
| Are prerequisites visible elsewhere? | **Read in source code:** `CLAUDE.md:21` documents pnpm installation. `.github/workflows/ci.yml:85-101` installs uv, runs `uv python install 3.10 3.13`, then calls `fillInstalls()` from `test/e2e/install.ts`. The same setup repeats for other Node jobs. |
| Is the Python requirement real? | **Read in source code:** `test/helpers/pytest-env.ts` fixes `PYTHONS` to 3.10 and 3.13, uses only managed Pythons, disables automatic Python downloads and returns an absent-Python reason from `findPython()`. `syncFixture()` documents absent uv or Python as a skip result. `test/e2e/install.ts` checks both Pythons; `fillInstalls()` exits 1 when any fixture install fails. This supports the risk but does not prove a fresh-sandbox run. |
| Does CLAUDE contain the proposed bindings summary? | **Read in source code:** it contains process links, verification policy and package-manager instructions, but no single summary of stack, verification scripts, default branch, CI provider and tracker. |

## Ownership and recommendation

**Inferred:** spec 010 owns contributor validation environment parity with CI: D4 (Node floor), D5 (checks and fixture caches), D7 (version matrix), and D13 (compiler and typecheck). Spec 005 D3 and D6 touch the README and agent instruction surfaces, but describe product adoption rather than contributor provisioning.

Approve or decline a bounded contributor-bootstrap row. If approved, keep verification instructions consistent with affected checks and CI; listing `pnpm run test` must not silently replace the existing rule against routine local full-suite runs. Decide whether bootstrap only checks Python prerequisites or installs them, whether uv itself is assumed present, and whether fixture-cache warming is optional. A compact command that hides missing coverage would defeat the purpose.

Open uncertainty: fresh-worktree bootstrap success, clean-sandbox pytest behavior, network/install cost, and the desired uv installation policy remain unverified. Existing holds are unchanged.
