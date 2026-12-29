// Use the daemon's actual stable 0.1.812 lock code, not a second implementation.
import { registerHooks } from "node:module";

registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith(".") && specifier.endsWith(".js")) {
      return next(`${specifier.slice(0, -3)}.ts`, context);
    }
    return next(specifier, context);
  },
});
const core = (path) => import(`../../../../../../src/core/${path}.ts`);
const { acquireSlowSlot, heldPermits } = await core("slow/slot");
const { slotFiles } = await core("slow/slot-files");
const [base, common, mode] = process.argv.slice(2);
const group = "browser";
const dir = slotFiles(group).dir(base, common);
const request = { group, dir, owner: { pid: process.pid, worktreeId: "stable" } };
const slot = acquireSlowSlot(request);
if (mode === "hold") {
  if (!slot) throw new Error("a fresh permit must be available");
  console.log("held");
  process.stdin.resume();
  setTimeout(() => process.exit(1), 30000).unref();
} else if (mode === "busy") {
  if (slot) throw new Error("native holder did not exclude stable");
  const [held] = heldPermits(request);
  console.log(held.record.worktreeId, held.record.files[0].path);
} else {
  if (!slot) throw new Error("native holder did not release its slot");
  slot.release();
}
