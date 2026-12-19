import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";

const sign = "scripts/macos-sign-binary.sh";
const scratch: string[] = [];
function temp() {
  const dir = mkdtempSync(join(tmpdir(), "rust release-"));
  scratch.push(dir);
  return dir;
}
afterEach(() => {
  for (const dir of scratch.splice(0)) rmSync(dir, { recursive: true, force: true });
});

it("signing is a no-op off macOS or with --dry-run, and ad-hoc without secrets", () => {
  execFileSync("bash", ["-n", sign]);
  const dir = temp();
  const binary = join(dir, "squeal");
  writeFileSync(binary, "fixture");
  const env = { PATH: `${dir}:${process.env.PATH}`, HOME: dir, TMPDIR: dir };
  writeFileSync(join(dir, "uname"), "#!/bin/sh\necho Linux\n", { mode: 0o755 });
  expect(execFileSync(sign, [binary], { env, encoding: "utf8" })).toMatch(/not macOS/);
  writeFileSync(join(dir, "uname"), "#!/bin/sh\necho Darwin\n");
  writeFileSync(join(dir, "codesign"), '#!/bin/sh\necho "$*"\n', { mode: 0o755 });
  const dry = execFileSync(sign, ["--dry-run", binary], { env, encoding: "utf8" });
  expect(dry).toMatch(/dry-run/);
  expect(dry).not.toContain("--sign");
  const adHoc = execFileSync(sign, [binary], { env, encoding: "utf8" });
  expect(adHoc).toContain(`--force --sign - ${binary}`);
  expect(adHoc).toContain("no Apple signing secrets configured; applied ad-hoc signature");
});

it.each(["Accepted", "Invalid"])(
  "notary %s: checks the verdict and removes key material",
  (status) => {
    const dir = temp();
    const binary = join(dir, "squeal");
    writeFileSync(binary, "fixture");
    for (const [command, body] of Object.entries({
      uname: "echo Darwin",
      uuidgen: "echo keychain-password",
      base64: "cat",
      security: 'echo "$*" >&2; echo "$1" >> "$HOME/log"',
      codesign: 'echo "$*" >&2; echo "$2" >> "$HOME/log"',
      ditto: "true",
      xcrun: 'echo "$*" >&2; echo "$1 $2 $4" >> "$HOME/log"',
      plutil: `echo ${status}`,
    })) {
      writeFileSync(join(dir, command), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
    }
    const result = spawnSync(sign, [binary], {
      encoding: "utf8",
      env: {
        PATH: `${dir}:${process.env.PATH}`,
        HOME: dir,
        TMPDIR: dir,
        APPLE_SIGNING_CERTIFICATE_P12: "private-cert",
        APPLE_SIGNING_CERTIFICATE_PASSWORD: "private-password",
        APPLE_SIGNING_IDENTITY: "private-identity",
        APPLE_NOTARY_KEY: "private-key",
        APPLE_NOTARY_KEY_ID: "private-id",
        APPLE_NOTARY_ISSUER_ID: "private-issuer",
      },
    });
    expect(result.status).toBe(status === "Accepted" ? 0 : 1);
    expect(result.stdout + result.stderr).not.toMatch(/private-|keychain-password/);
    expect(readFileSync(join(dir, "log"), "utf8")).toContain(
      "import\nset-key-partition-list\n--options\n--strict\nnotarytool submit --wait\ndelete-keychain\n",
    );
    expect(readdirSync(dir).filter((name) => name.startsWith("squeal-sign."))).toEqual([]);
  },
);
