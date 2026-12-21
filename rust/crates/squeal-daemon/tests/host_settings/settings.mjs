// TypeScript 0.1.812's daemon settings for the host pool (row 032-372): `repositoryRootOf`,
// `capacityReader` and `#poolCapacity`'s choice of numbers, over the repository's `src/core`
// (byte-identical to `squeal--v0.1.812` for these files) without a build.
//   node settings.mjs < cases.json
// A case: { root, common, env: { HOME?, XDG_CONFIG_HOME? }, cpus, last }. Says one JSON array.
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
const { capacityReader, repositoryRootOf } = await core("daemon/user-config");

let input = "";
for await (const chunk of process.stdin) input += chunk;
const out = [];
for (const c of JSON.parse(input)) {
  try {
    out.push(one(c));
  } catch (error) {
    // Row 032-403: Node 22's JSON.stringify throws on a deep value a problem quotes.
    out.push({ error: String(error) });
  }
}
process.stdout.write(JSON.stringify(out));

function one(c) {
  const repositoryRoot = repositoryRootOf(c.root, c.common);
  const notes = [];
  const read = capacityReader({
    repositoryRoot,
    env: c.env,
    cpus: c.cpus,
    lastNote: () => c.last,
    note: (text) => notes.push(text),
  });
  const { hostSlots, projectSlots, backgroundShare } = read();
  return {
    repositoryRoot,
    // `TierCapacity` and `createPermitPool`: whole slots, at least 1.
    hostSlots: Math.max(1, Math.floor(hostSlots)),
    backgroundShare,
    project: projectSlots === undefined ? null : { id: repositoryRoot, slots: projectSlots },
    notes,
  };
}
