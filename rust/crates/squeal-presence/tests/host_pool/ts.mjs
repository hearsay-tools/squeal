// TypeScript's own pool file code, run against the Rust file layer (row 032-360). Imports the
// repository's `src/core` sources, byte-identical to `squeal--v0.1.812` for these files, without
// a build: `.js` specifiers resolve to their `.ts` sources.
import { registerHooks } from "node:module";

registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith(".") && specifier.endsWith(".js")) {
      return next(`${specifier.slice(0, -3)}.ts`, context);
    }
    return next(specifier, context);
  },
});
const core = (path) => import(`../../../../../src/core/${path}.ts`);
const { takePermit } = await core("slow/slot");
const { readRecord } = await core("slow/slot-holding");
const { readMarks, writeMark } = await core("capacity/marks");

const [, , command, ...args] = process.argv;
const say = (line) => process.stdout.write(`${line}\n`);

switch (command) {
  // hold <path> <worktreeId>: takes the permit, says `held` (or `busy`), keeps it until stdin ends.
  case "hold": {
    const db = takePermit(args[0], { pid: process.pid, worktreeId: args[1] });
    if (db === null) {
      say("busy");
      break;
    }
    say("held");
    process.stdin.resume();
    await new Promise((done) => process.stdin.on("end", done));
    db.close();
    break;
  }
  // take <path> <worktreeId>: takes once and closes: `took` or `busy`.
  case "take": {
    const db = takePermit(args[0], { pid: process.pid, worktreeId: args[1] });
    say(db === null ? "busy" : "took");
    db?.close();
    break;
  }
  // record <path>: `readRecord`, as JSON.
  case "record":
    say(JSON.stringify(readRecord(args[0])));
    break;
  // write <dir> <mark JSON>: `writeMark`.
  case "write":
    writeMark(args[0], JSON.parse(args[1]));
    say("written");
    break;
  // read <dir> <ownId> <now>: `readMarks`, as JSON.
  case "read":
    say(JSON.stringify(readMarks(args[0], args[1], Number(args[2]))));
    break;
  default:
    throw new Error(`unknown command ${command}`);
}
