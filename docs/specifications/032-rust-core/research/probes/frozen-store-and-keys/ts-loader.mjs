// Throwaway: maps a relative `./x.js` import to `./x.ts` when only the .ts exists, so Node's
// built-in type stripping can load Squeal's key modules without a build.
import { register } from "node:module";
register("data:text/javascript," + encodeURIComponent(`
import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
export async function resolve(spec, ctx, next) {
  if (spec.startsWith(".") && spec.endsWith(".js") && ctx.parentURL) {
    const url = new URL(spec, ctx.parentURL);
    const ts = url.href.slice(0, -3) + ".ts";
    if (!existsSync(fileURLToPath(url)) && existsSync(fileURLToPath(ts))) return next(ts, ctx);
  }
  return next(spec, ctx);
}`));
