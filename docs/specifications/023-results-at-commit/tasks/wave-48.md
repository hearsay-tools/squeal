# Wave 48 (row 023-106): pins for two order rules of `squeal proof`. Use /worker.

The human, 2026-12-01 (task 8e9f68fe, architecture recount; coordinator 66d49005). Design: `research/proof-order-pins.md`. Spec: D5.7 (b) and (d), D7.6.

Shape: slice, tests only. Nothing under `src/` changes in your commits. Do not edit `docs/`, `package.json` or `plugins/*/dist`. Do not run `pnpm run build`. No full suite. These tests make real git checkouts and run Vitest in a child process, which Squeal's affected results cover slowly: run each test file you touch directly, always as `timeout 600 pnpm exec vitest run <explicit path>`, never without the timeout. Finish with `pnpm run lint` and `pnpm run typecheck`, then read `squeal status --wait 60000 <each test file you changed>`.

Outcome: two tests, each of which fails when one line of `prove()` (`src/cli/proof.ts:152-246`) moves.

Read: `src/cli/proof.ts:152-246`; `test/cli/commit-side-pins-kit.ts` (`proofRepo`, `mockDaemons` and its `onAsk`, `putKeyRow`, `putClosure`, `TEST`, `KEY_A`); `test/cli/commit-side-pins-proof-run.test.ts:28-43` (a minimal proof on a stand-in commit daemon); `test/cli/proof-kit.ts` (`prove`); `test/cli/proof-control.test.ts` (all); `test/cli/proof-repeat.test.ts:20-45` (a test file that writes to a path from its environment).

## Pin 1: the commit daemon is asked for the green side before the red side's checkout

New file `test/cli/proof-order.test.ts`. First edit, offered as a lead:

```ts
const repo = proofRepo(); // no seedRedFailure: the red side runs, in one real checkout
const log: string[] = [];
const { tree, ports } = mockDaemons(repo.f, { onAsk: () => log.push("green ask") });
putKeyRow(repo.f, tree, TEST, KEY_A);
putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);
const link = linkInstall().install;
const install: typeof link = async (...at) => {
  log.push("red checkout");
  return link(...at);
};
const res = await prove(repo.f, { files: [TEST.path], base: repo.base }, { cacheRoot: repo.f.cacheRoot, install, daemons: ports });
expect(log, res.why).toEqual(["green ask", "red checkout"]);
```

The install runs once per temporary checkout, before that checkout is keyed or run, and the green side is the stand-in daemon, so the only real checkout is the red side's. If the log holds more entries than two, find out which call made each before you loosen the assertion: the pin is "the first `green ask` comes before the first `red checkout`", and both must be there.

## Pin 2: the control run comes after the green side

A proof under a condition (`--env`) runs green, red and the control each in its own checkout; that is three real checkouts and cannot be fewer. Make the test file say which run it is: append one line to the path in `process.env.PROOF_LOG`, naming the version of the test (old or new) and whether the condition's variable is set. Pass `PROOF_LOG` in the `env` argument of `prove` (its fourth), pointing outside the repository fixture. Expected order of lines: the red side's (old test, under the condition), the green side's (new test, under the condition), the control's (old test, without the condition).

Put it where it costs least: extend the `--repeat` case of `test/cli/proof-control.test.ts` if every assertion it has still holds with the write (it stores nothing), else add a case there. Do not change what the existing cases assert.

## Show that each pin fails on the swap

For each pin: move the line in `src/cli/proof.ts` (pin 1: `await open.admit(proving)` to after the `const red = ...` statement; pin 2: the `const control = ...` statement to before `await open.run(decided)`), run the pin with the timeout, keep the failing output, restore the file with `git checkout src/cli/proof.ts`. `git status --short src/` is empty before you commit.

Owns: `test/cli/proof-order.test.ts` (new), `test/cli/proof-control.test.ts`. Leave alone: everything under `src/`, the kits (`commit-side-pins-kit.ts`, `proof-kit.ts`, `status-at-kit.ts`); if a kit lacks what you need, say so and stop.

Done when:
- `timeout 600 pnpm exec vitest run test/cli/proof-order.test.ts test/cli/proof-control.test.ts` passes, on the development Node and on the floor: `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH timeout 600 pnpm exec vitest run test/cli/proof-order.test.ts test/cli/proof-control.test.ts`.
- Each pin failed on its swap, with the output in your final message.
- `git diff --stat <base>..HEAD` lists test files only; lint and typecheck pass.

Final message: the two tests by name, how many real checkouts each makes, the two failing outputs from the swaps, the passing outputs, and anything the kit could not do.
