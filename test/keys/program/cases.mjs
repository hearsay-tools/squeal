/*
 * Prints the validity cases of one kind (test/keys/validity/cases) as JSON, for
 * corpus.py: node cases.mjs <kind>. Node strips the types itself; only the `.js`
 * of an import has to become `.ts`.
 */
import { existsSync } from "node:fs";
import { registerHooks } from "node:module";
import { fileURLToPath } from "node:url";

registerHooks({
  resolve(name, context, next) {
    if (name.startsWith(".") && name.endsWith(".js")) {
      const source = new URL(name.replace(/\.js$/, ".ts"), context.parentURL);
      if (existsSync(fileURLToPath(source))) return next(source.href, context);
    }
    return next(name, context);
  },
});
const { CASES } = await import("../validity/cases/index.ts");
const wanted = CASES.filter((c) => c.kind === process.argv[2]);
process.stdout.write(
  JSON.stringify(
    wanted.map(({ name, input, ownCompileCache }) => ({ name, input, ownCompileCache })),
  ),
);
