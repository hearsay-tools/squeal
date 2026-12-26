// The Docker of this machine, for the tests that need a real container. Never
// pulls or builds an image.
import { spawnSync } from "node:child_process";

export const docker = (...args: string[]) =>
  spawnSync("docker", args, { encoding: "utf8", timeout: 30_000 });
export const DOCKER = docker("info", "--format", "{{.ServerVersion}}").status === 0;
export const imageId = (ref: string) => {
  const r = docker("image", "inspect", "--format", "{{.Id}}", "--", ref);
  return r.status === 0 ? r.stdout.trim() : null;
};

/**
 * An already-local image with Node 22.19 or later: `SQUEAL_TEST_NODE_IMAGE`,
 * else an official `node` image whose `NODE_VERSION` says so. Never pulled.
 * Another image can have that variable and not run a command as Node's does:
 * GitHub's runners come with one (032-876).
 */
function localNodeImage(): string | undefined {
  if (!DOCKER) return undefined;
  const named = process.env.SQUEAL_TEST_NODE_IMAGE;
  if (named !== undefined && named !== "") return imageId(named) === null ? undefined : named;
  const listed = docker("images", "--format", "{{.Repository}}:{{.Tag}}");
  return listed.stdout
    .split("\n")
    .filter((ref) => /^(?:docker\.io\/(?:library\/)?)?node:/.test(ref) && !ref.includes("<none>"))
    .find((ref) => {
      const env = docker("image", "inspect", "--format", "{{json .Config.Env}}", "--", ref);
      const found = /"NODE_VERSION=v?(\d+)\.(\d+)/.exec(env.stdout);
      const [major, minor] = [Number(found?.[1]), Number(found?.[2])];
      return found !== null && (major > 22 || (major === 22 && minor >= 19));
    });
}
export const NODE_IMAGE = localNodeImage();
