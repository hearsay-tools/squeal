// Row 032-987. For a user of a beta up to 0.2.0-beta.190 whose Codex renewed
// its Squeal plugin from the marketplace: puts the beta's files back into the
// plugin folder, so that the hooks Codex already trusts run again and
// `squeal update` and rollback stop refusing. Run it with `node <this file>`.
// It writes a file only if its bytes equal the original that the installation
// saved in previous.json, so never one the user edited. Codex renews the
// plugin again at the next commit in the marketplace.
import fs from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const data = process.env.XDG_DATA_HOME || join(homedir(), ".local/share");
const native = process.env.SQUEAL_NATIVE_HOME || join(data, "squeal/native");
const exe = join(native, "current/bin/squeal");
const { originals } = JSON.parse(fs.readFileSync(join(native, "previous.json"), "utf8"));
let count = 0;
for (const { path, original } of originals) {
  if (!path.includes("/plugins/cache/hearsay/squeal/") || !original?.file) continue;
  if (!fs.existsSync(path) || fs.readFileSync(path, "base64") !== original.file) continue;
  const event = /\/dist\/([a-z-]+)\.mjs$/.exec(path)?.[1];
  let text;
  if (event)
    text = `import { spawnSync } from 'node:child_process';\nprocess.exitCode = spawnSync(${JSON.stringify(exe)}, ['hook','codex','${event}'], {stdio:'inherit'}).status ?? 1;\n`;
  else if (/\/bin\/squeal(-launcher)?$/.test(path))
    text = `#!/bin/sh\n# squeal-launcher format 11\nexec '${exe.replaceAll("'", "'\\''")}' "$@"\n`;
  else continue;
  fs.writeFileSync(path, text);
  fs.chmodSync(path, event ? 0o644 : 0o755);
  count++;
}
console.log(`${count} files put back`);
