# 032-470: remote pnpm before the first run

2026-12-22. [Candidate 4](../tasks/beta-7.md#470-remote-pnpm-on-node-22),
`4cee5957666c2bfbbbd032e31bc1d684412871ca`. **Fix fresh bootstrap selection,
not the pin or the dependency install.** Approval needed for both bootstrap
scripts. No managed rerun. The floor still has no test verdict.

| Question | Finding | Evidence |
| --- | --- | --- |
| First divergence? | Node 22.19.0 supplies Corepack 0.34.0. Enabling it puts an executable but incompatible `pnpm` first. Official 26.13.0 supplies no Corepack. | verified by experiment, staged bootstrap |
| Unsupported fixture? | No. Both pnpm 12.30.1 (434) and 12.15.0 (staged `package.json`) work on both Nodes without the shim. Changing pins between these two does not repair it. | verified by experiment, matrix below |
| Upstream or Squeal? | The upstream launcher requests an absent file even without Squeal. Squeal can create and prefer that very launcher instead of provisioning the working package. Not a Rust-only regression. | verified by experiment, candidate 4 |
| What does 434 prove? | The reported failure fits this mechanism before `Start`. Neither the origin of the guest shim nor the successful guest's launcher was recorded. The local floor PATH also offered the Node 26 bin for pnpm. | inferred from the sanitized 434 report at `fdb61daefc`, `research/beta-7-managed.md` |

## Smallest reproduction

**Verified by experiment, Linux x64, official Node 22.19.0.** In an empty
disposable home with that Node and its bundled Corepack first, no other
manager, isolated XDG and temp directories, and a new working directory:

```sh
mkdir -p "$HOME/.local/bin"
corepack enable --install-directory "$HOME/.local/bin"
export PATH="$HOME/.local/bin:$PATH"
printf '%s\n' '{"packageManager":"pnpm@12.30.1"}' > package.json
pnpm --version
pnpm --version
```

Both calls exit 1. Only the first announces a download. The shim resolves to
`corepack/dist/pnpm.js` under Node 22.19.0. Its cache has `bin/pnpm.mjs`
and a `.corepack` record selecting `bin/pnpm.cjs`, which does not exist.
Same result for 12.15.0. No lockfile, dependency, runner, SSH or lease needed.

**Read in source code.** Corepack 0.34.0 `dist/lib/corepack.cjs:21775-21778`
maps all pnpm `>=6.0.0` to that CJS file. Both published packages declare
Node `>=18`, `bin.pnpm` = `pnpm` at package root, and `postinstall` =
`node install.js`. They ship `bin/pnpm.mjs` as the Corepack bridge, not
a CJS entry. The root launcher is not a JS file to run with `node`.

**Verified by experiment, 22.19.0.** Corepack 0.34.7 supports this Node
and maps pnpm `>=11.0.0` to the MJS bridge. With its shim first and a clean
cache, two version calls per pin returned the exact pin. With a cache left
by 0.34.0, both calls per pin still failed looking for CJS. Replacing the
launcher alone is not a migration. Corepack 0.37.0's declared Node ranges
exclude 22.19.0 (read in its package metadata).

## Frozen install controls

**Verified by experiment, disposable Boat only.** Expanded the staged Rust
and TypeScript `NODE_SCRIPT` literals and compared them byte for byte: equal.
Ran the shell with a nonmatching Node, using its checksum-checked official
archives. Separate HOME, XDG, temp and manager caches per cell. For the
profile cells replayed bootstrap with the same extracted Node in an empty
home and sourced its `.profile`. The no-shim control exposed the official
Node bin directly. No other pnpm on the base PATH. Used the staged JS
`hostTools`, `managerEnv` and `runOutput` with `sh -c 'pnpm install
--frozen-lockfile'`, not a rebuilt release or the full transport.

Seed per Node and pin: private ESM `fixture434`, dev dependencies Vitest
5.0.3 and ESLint 9.39.1. Used npm's exact pnpm package bin for `pnpm install
--ignore-scripts --no-frozen-lockfile`, then `pnpm install --ignore-scripts
--offline --frozen-lockfile` in another tree. All four pairs succeeded.
Copied only manifest and lock to each install tree. Warm means a second
bare tree sharing that cell's manager cache, not an unchanged-install skip.

| Node / npm | First pnpm resolved | 12.30.1 cold / warm | 12.15.0 cold / warm |
| --- | --- | --- | --- |
| 22.19.0 / 10.9.3, profile | Corepack 0.34.0 shim | 1 / 1 | 1 / 1 |
| 22.19.0 / 10.9.3, no shim | provisioned `.bin/pnpm` | 0 / 0 | 0 / 0 |
| 26.13.0 / 11.20.0, profile | provisioned `.bin/pnpm` | 0 / 0 | 0 / 0 |

Failures had the same missing CJS entry and no provisioned manager.
Successes had both dependencies and the exact `pnpm --version`.
The resolved `pnpm/pnpm` was a native ELF byte-identical to the matching
`@pnpm/exe.linux-x64/pnpm`. The host, `node -v` and `pnpm exec node -v`
matched the row's Node. That child version is not the runtime of the native
CLI. All locks stayed byte-identical.

## Where selection happens

**Read in source code, candidate 4.** Paths below are relative to
`rust/crates/squeal-remote/src/` and `src/core/runner-host/remote/`.

1. `providers/proxmox/acquire.{rs,ts}` calls shared `providers/bootstrap/node.{rs,ts}`.
   Matching Node returns immediately. Otherwise the script links tools,
   prepends the local bin in login files and enables pnpm and Yarn shims
   when Corepack is present. This precedes optional `remote.setup` (029 D2, 026 D13).
2. Rust `connect/paths.rs:48-62` launches Node with the bundle's `runner-host
   --tree`. `connect/session.rs:58-77,123-156,191-196` prepares the tree,
   including `Install`, before `Start`. TS `connect.ts:383-392,445-484`
   has the same order. The recipient is JS: `src/cli/runner-host.ts:88`,
   `src/core/runner-host/host.ts:365`, then `tree-host.ts:278-297`. A fix
   confined to Rust `package_manager.rs` would miss this path.
3. `tree-install.ts:92-109` and `package-manager.ts:108-122,151-182` match
   Rust `tree_install.rs:87-107` and `package_manager.rs:109-133,179-218`.
   Append the host Node directory. Any executable pnpm on PATH wins. Only
   absence triggers npm provisioning of the validated pin into the machine
   cache and prepending its `.bin`. Expose the PATH even on unchanged trees.
   Record success only after the command succeeds. See [026-22](../../026-tiered-and-cloud-execution/tasks/wave-8.md),
   026-25 and 021 D10.

## Ownership and regression check

**Verified by experiment, candidate 4 and 22.19.0.** Bootstrap replaced a
fixture pnpm symlink in the target directory and shadowed a later PATH tool.
Repeating with matching Node left the shim. Corepack 0.34.0 `enable
--install-directory <empty> yarn` created only `yarn` and `yarnpkg`.
The staged selector honored wrappers first on absolute, relative and empty
PATH entries. Each received only the frozen command once and propagated
exit 37. A relative wrapper delegating to 0.34.7 with pnpm 12.30.1 succeeded,
then changing only the ESLint specifier against the lock yielded one
outdated-lockfile failure. One invocation per request, no npm provisioning.

**Inferred, proposal only.** Own the fresh case in both shared Node bootstraps.
Do not introduce a pnpm/pnpx shim ahead of user tools. Preserve Corepack and
Yarn availability without overwriting existing managers. Keep PATH-first
selection after setup, including wrappers and working user shims. No speculative
version calls on user commands, no retry or error-text fallback after a real
install, no pin change. This changes observable bootstrap behavior even for
other pnpm releases and setup scripts expecting pnpm before tree install.
Require joint approval and a shared parity case under 032 D13/D15. Both `tests/remote/agent37/node.rs`
(in `squeal-remote`) and `test/runner-host/remote/providers/agent37-node.test.ts`
assert the exact enable arguments.

Smallest paired regression: fake bundled Corepack creates a failing pnpm on
unqualified enable. Source the profile, then install a locked pinned tree.
Require the exact pin provisioned once, one frozen call, reuse on a second
tree, PATH on unchanged, and Yarn retained. With an existing or setup-provided
manager require zero npm calls and one unchanged failure on a bad lock.
Keep both real-Node controls. **Open:** existing unmarked shims cannot be
attributed to Squeal from link shape alone. Fresh prevention will not repair
them. Do not remove, bypass or clear user state without separate authority.

Public inputs: [Node 22.19.0](https://nodejs.org/dist/v22.19.0/) and
[26.13.0](https://nodejs.org/dist/v26.13.0/) Linux x64 archives and SHASUMS256;
[pnpm 12.30.1](https://registry.npmjs.org/pnpm/-/pnpm-12.30.1.tgz),
[12.15.0](https://registry.npmjs.org/pnpm/-/pnpm-12.15.0.tgz),
[Corepack 0.34.7](https://registry.npmjs.org/corepack/-/corepack-0.34.7.tgz)
and [Corepack metadata](https://registry.npmjs.org/corepack).
