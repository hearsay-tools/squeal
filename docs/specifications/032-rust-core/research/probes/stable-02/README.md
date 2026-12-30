# S3 comparison probes

Throwaway research tools. They are not product checks or an equivalence suite.

Inputs are stable `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe` and published
beta.255 `cd67d09146002c60db4092edb2645aa9b73f8d60`. Never use the committed
TypeScript bundle of an arbitrary branch as stable. The workflow builds the
stable tag source and verifies the beta archive's SHA-256 from the brief.

`inventory.mjs <stable source> <beta source> <output>` runs from a checkout
with an installed TypeScript AST API. It supports the transitive TypeScript
6 API when TypeScript 7 exposes only its version. It reads source only:

- `titles.json`: literal test titles, preserving parameterized title templates
  without inventing their expansions; excludes evals, fixtures, docs, kit and
  helpers below `test/`.
- `policy.json`: expanded outer policy SHAPE leaves in both languages.
- `nested-policy.json`: project entry fields and personal config SHAPE leaves.
- `commands.json`, `parser-flags.json`: dispatch and flag-string candidates.
  The latter includes private child-process arguments, and misses generic
  `split_once('=')` handling; it is not a public-parser compatibility verdict.
- `environment.json`: recognizable environment access expressions and paths.
  Dynamic names and helper-based reads need tracing.
- `environment-spellings.json`, `json-spellings.json`: source spelling indexes,
  not evidence that a key is read in the same object or has the same effect.
  Rust indexes include quoted comments and inline tests. JavaScript retained
  in the source tree is not necessarily on a shipping execution path.
- `json-declarations.json`: TypeScript interface/type field candidates, including
  internal declarations; not a public JSON schema.

`paired.py <stable CLI mjs> <beta binary> <output>` uses an isolated HOME,
XDG directories, Git repository and store in its own TMPDIR. It stops both
fixtures and deletes only its own temporary directory. It records every
command, code, stdout, stderr and recursive JSON field-name set. It checks
that each implementation really executes a failing file, then observes an
edit's recovery. The delivery extension uses the built Claude Code hook
bundles for stable and the native hook entry for beta, with a live Python
parent throughout the session. No attended-session idle wake is tested.

The native command argument is `post-tool-batch`; the JSON hook event is
`PostToolBatch`. Run 52676874235 confused these, so its native hook exit 2
is a fixture failure. Its stable observations remain in the evidence.

Repeated or expensive work belongs in the probe job in `rust.yml` on
`probe/s3-6524.176`, never in a live checkout or installation. The workflow
changes are probe infrastructure and must not be integrated into main.
The report and evidence identify which jobs were actually run.
