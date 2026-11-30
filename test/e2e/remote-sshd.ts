import { execFileSync, spawn, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { type AddressInfo, createServer } from "node:net";
import { dirname, join } from "node:path";

/*
 * Spec 029 D2.5: a loopback `sshd` and a throwaway CA every remote end-to-end
 * test shares (first in `spec-026-agent37-world.ts`, row 026-16). The
 * `sshd` takes only a temporary key and runs every command with a HOME of
 * the test's, so the "machine" is a directory; an `ssh` first on PATH logs
 * in as this user and reads no real `~/.ssh`.
 */

/** A server certificate and the CA that signed it. */
export interface Certificates {
  /** The CA's PEM file, for `NODE_EXTRA_CA_CERTS`. */
  readonly caFile: string;
  readonly key: string;
  readonly cert: string;
}

/** Why this machine cannot run a loopback `sshd`, or `undefined`. */
export function remoteSshdMissing(): string | undefined {
  if (process.platform === "win32") return "Windows";
  for (const tool of ["ssh", "ssh-keygen"]) {
    if (spawnSync("sh", ["-c", `command -v ${tool}`]).status !== 0) return `no ${tool}`;
  }
  return existsSync("/usr/sbin/sshd") ? undefined : "no /usr/sbin/sshd";
}

/** A CA and a server certificate for `localhost`, 127.0.0.1 and `*.squeal.test`. */
export function certificates(dir: string): Certificates {
  mkdirSync(dir, { recursive: true });
  const ssl = (args: string[]) => execFileSync("openssl", args, { cwd: dir, stdio: "pipe" });
  const ec = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"];
  ssl(
    ["req", "-x509", ...ec, "-keyout", "ca.key", "-out", "ca.pem", "-days", "2"]
      .concat(["-subj", "/CN=squeal-e2e-ca", "-addext", "basicConstraints=critical,CA:TRUE"])
      .concat(["-addext", "keyUsage=critical,keyCertSign"]),
  );
  ssl(["req", ...ec, "-keyout", "server.key", "-out", "server.csr", "-subj", "/CN=localhost"]);
  writeFileSync(
    join(dir, "san.ext"),
    "subjectAltName=DNS:localhost,IP:127.0.0.1,DNS:*.squeal.test\n",
  );
  ssl(
    ["x509", "-req", "-in", "server.csr", "-CA", "ca.pem", "-CAkey", "ca.key"].concat([
      "-CAcreateserial",
      "-out",
      "server.pem",
      "-days",
      "2",
      "-extfile",
      "san.ext",
    ]),
  );
  return {
    caFile: join(dir, "ca.pem"),
    key: readFileSync(join(dir, "server.key"), "utf8"),
    cert: readFileSync(join(dir, "server.pem"), "utf8"),
  };
}

/** A free TCP port on 127.0.0.1, by listening on 0 and closing. */
async function freePort(): Promise<number> {
  const probe = createServer();
  await new Promise<void>((resolve) => probe.listen(0, "127.0.0.1", resolve));
  const port = (probe.address() as AddressInfo).port;
  await new Promise<void>((resolve) => probe.close(() => resolve()));
  return port;
}

export interface Sshd {
  readonly port: number;
  /** The private key it accepts: the `sshKeyPath` the provider is given. */
  readonly key: string;
  /** A directory to put first on PATH: its `ssh` logs in as this user and reads only `-F /dev/null`. */
  readonly bin: string;
  stop(): void;
}

/**
 * A non-root `sshd` on 127.0.0.1 (and each of `options.listen`'s loopback
 * addresses: Linux routes all of 127/8 here) whose logins run in `home`
 * with it as HOME and this Node on PATH.
 */
export async function startSshd(
  dir: string,
  home: string,
  options: { readonly listen?: readonly string[] } = {},
): Promise<Sshd> {
  mkdirSync(dir, { recursive: true });
  mkdirSync(home, { recursive: true });
  const at = (name: string) => join(dir, name);
  const runtime = at("runtime");
  mkdirSync(runtime, { recursive: true });
  execFileSync("ssh-keygen", ["-q", "-t", "ed25519", "-N", "", "-f", at("host")]);
  execFileSync("ssh-keygen", ["-q", "-t", "ed25519", "-N", "", "-f", at("id")]);
  writeFileSync(at("authorized_keys"), readFileSync(at("id.pub")));
  const port = await freePort();
  writeFileSync(
    at("sshd_config"),
    [
      `Port ${port}`,
      ...(options.listen ?? ["127.0.0.1"]).map((address) => `ListenAddress ${address}`),
      `HostKey ${at("host")}`,
      `AuthorizedKeysFile ${at("authorized_keys")}`,
      "StrictModes no",
      "UsePAM no",
      "PidFile none",
      // This machine's Node first on PATH, as Squeal's Node install puts its own there,
      // and a private XDG_RUNTIME_DIR so the mock instance has its own capacity pool.
      `ForceCommand HOME=${home}; XDG_RUNTIME_DIR=${runtime}; PATH=${dirname(process.execPath)}:/usr/bin:/bin; export HOME XDG_RUNTIME_DIR PATH; cd "$HOME" && exec /bin/sh -c "$SSH_ORIGINAL_COMMAND"`,
      "",
    ].join("\n"),
  );
  const sshd = spawn("/usr/sbin/sshd", ["-D", "-e", "-f", at("sshd_config")], {
    stdio: ["ignore", "ignore", "pipe"],
  });
  let log = "";
  sshd.stderr?.setEncoding("utf8").on("data", (chunk: string) => {
    log += chunk;
  });
  const deadline = Date.now() + 15_000;
  while (!log.includes("Server listening")) {
    if (Date.now() > deadline || sshd.exitCode !== null) throw new Error(`sshd: ${log}`);
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  const ssh = execFileSync("sh", ["-c", "command -v ssh"], { encoding: "utf8" }).trim();
  const user = execFileSync("id", ["-un"], { encoding: "utf8" }).trim();
  const bin = at("bin");
  mkdirSync(bin, { recursive: true });
  writeFileSync(
    join(bin, "ssh"),
    `#!/bin/sh\nexec ${JSON.stringify(ssh)} -F /dev/null -o User=${user} "$@"\n`,
  );
  chmodSync(join(bin, "ssh"), 0o755);
  return { port, key: at("id"), bin, stop: () => sshd.kill("SIGTERM") };
}
