import { main } from "../../../src/cli/main.js";

/*
 * Spec 032 D7: TypeScript's `main()` in a Node process of its own, for a
 * case that carries locale variables (`CliCase.locale`) or names this
 * runtime's version (`CliCase.ownProcess`). ICU reads the default locale
 * once, when Node starts, so the in-process run cannot take the case's; the
 * test process reports the fixed test version, this one `package.json`'s.
 * Started by `runTypeScriptProcess` (`parity.ts`) through tsx, with the
 * case's environment; the clock is `SQUEAL_TEST_NOW_MS`, passed as `now` as
 * `runInProcess` does.
 */

const now = Number(process.env.SQUEAL_TEST_NOW_MS);
if (!Number.isFinite(now)) throw new Error("ts-main: SQUEAL_TEST_NOW_MS is not a number");
const code = await main(process.argv.slice(2), {
  stdout: (text) => {
    process.stdout.write(text);
  },
  stderr: (text) => {
    process.stderr.write(text);
  },
  cwd: process.cwd(),
  env: process.env,
  now: () => now,
});
process.exitCode = code;
