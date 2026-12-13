// Clone-local coordination only. A successful check is not review, CI or permission to push.
import { spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";

export const landingRef = "refs/hsq-local/squeal-landing";
const usage = `node scripts/landing-queue.ts status | join <sha> | check <ticket> <sha> |
  withdraw <ticket> <sha> | recover <owner> <ticket> <sha> --confirm`;
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const oid = /^(?!0+$)(?:[0-9a-f]{40}|[0-9a-f]{64})$/;
type Entry = { owner: string; ticket: string; sha: string };

function run(args: string[], input?: string) {
  const result = spawnSync(
    "git",
    ["--no-replace-objects", "-c", "core.hooksPath=/dev/null", ...args],
    {
      env: { ...process.env, LC_ALL: "C", GIT_ALLOW_PROTOCOL: "", GIT_NO_LAZY_FETCH: "1" },
      encoding: "utf8",
      input,
    },
  );
  if (result.error) throw result.error;
  return result;
}

function checked(result: ReturnType<typeof run>) {
  if (result.status !== 0 || result.stderr)
    throw new Error(result.stderr || `git failed: ${result.signal ?? result.status}`);
  return result.stdout;
}

function readRef() {
  // for-each-ref warns and skips broken refs, and silently skips dangling symrefs.
  const symbolic = run(["symbolic-ref", "--no-recurse", "-q", landingRef]);
  if (symbolic.status !== 1 || symbolic.stderr)
    throw new Error(`Not a direct ref: ${landingRef} ${symbolic.stderr}`);
  const line = checked(
    run(["for-each-ref", "--format=%(refname) %(objectname) %(symref)", landingRef]),
  );
  if (!line) return "";
  const hash = line.split(" ")[1];
  if (!hash || !oid.test(hash) || line !== `${landingRef} ${hash} \n`)
    throw new Error(`Ambiguous ${landingRef}`);
  return hash;
}

function encode(generation: string, queue: Entry[]) {
  return JSON.stringify({ v: 1, generation, queue });
}

function readQueue(hash: string): Entry[] {
  if (!hash) return [];
  const raw = checked(run(["cat-file", "blob", hash]));
  const { generation, queue } = JSON.parse(raw);
  const invalid = new Error(`Malformed ${landingRef} at ${hash}`);
  if (typeof generation !== "string" || !uuid.test(generation) || !Array.isArray(queue))
    throw invalid;
  const owners = new Set<string>();
  const tickets = new Set<string>();
  const entries = queue.map(({ owner, ticket, sha }: Entry) => {
    if (
      typeof owner !== "string" ||
      !uuid.test(owner) ||
      typeof ticket !== "string" ||
      !uuid.test(ticket) ||
      typeof sha !== "string" ||
      !oid.test(sha) ||
      sha.length !== hash.length ||
      owners.has(owner) ||
      tickets.has(ticket)
    )
      throw invalid;
    owners.add(owner);
    tickets.add(ticket);
    return { owner, ticket, sha };
  });
  // Require our exact encoding, including unique JSON keys, and an actual blob, not a peeled tag.
  if (
    raw !== encode(generation, entries) ||
    checked(run(["hash-object", "--stdin"], raw)) !== `${hash}\n`
  )
    throw invalid;
  return entries;
}

function save(hash: string, queue: Entry[]) {
  // Never delete an empty queue. Even A -> A,B -> A must invalidate readers of the first A.
  const next = checked(run(["hash-object", "-w", "--stdin"], encode(randomUUID(), queue))).trim();
  if (!oid.test(next)) throw new Error("Expected queue blob ID");
  const result = run(["update-ref", "--no-deref", landingRef, next, hash]);
  if (result.status && /reference already exists|is at [a-f0-9]+ but expected /.test(result.stderr))
    return false;
  checked(result);
  return true;
}

function requireHead(sha: string) {
  if (!oid.test(sha) || checked(run(["rev-parse", "--verify", "HEAD^{commit}"])) !== `${sha}\n`) {
    throw new Error("Expected the full candidate SHA at HEAD");
  }
}

function joinQueue(queue: Entry[], owner: string, sha: string) {
  requireHead(sha);
  const prior = queue.find((entry) => entry.owner === owner);
  if (prior && prior.sha !== sha)
    throw new Error("Withdraw the previous ticket before joining with a new SHA");
  if (prior) return false;
  queue.push({ owner, ticket: randomUUID(), sha });
  return true;
}

function change(queue: Entry[], owner: string, args: string[]) {
  const [action, ...params] = args;
  if (action === "status" && !params.length) return false;
  if (action === "join" && params.length === 1) return joinQueue(queue, owner, params[0] ?? "");
  if (action === "recover") {
    if (params.length !== 4 || params.pop() !== "--confirm") throw new Error(usage);
    owner = params.shift() ?? "";
  } else if (action !== "withdraw" && action !== "check") throw new Error(usage);
  if (params.length !== 2) throw new Error(usage);
  const [ticket, sha] = params;
  const index = queue.findIndex(
    (entry) => entry.owner === owner && entry.ticket === ticket && entry.sha === sha,
  );
  if (index < 0)
    throw new Error("No matching owner, ticket and SHA. Check status before retrying.");
  if (action === "check") {
    if (index !== 0) throw new Error(`Waiting behind ${queue[index - 1]?.owner}`);
    requireHead(sha ?? "");
    return false;
  }
  queue.splice(index, 1);
  return true;
}

function taskOwner() {
  for (const key of [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
  ]) {
    if (process.env[key] !== undefined) throw new Error(`Unset ${key} to use the current worktree`);
  }
  const { HSQ_TASK_ID, CEZ_TASK_ID } = process.env;
  const owner = HSQ_TASK_ID ?? CEZ_TASK_ID;
  if (!owner || !uuid.test(owner) || (CEZ_TASK_ID !== undefined && owner !== CEZ_TASK_ID)) {
    throw new Error("Expected an unambiguous Squawk task ID");
  }
  return owner;
}

function main() {
  const owner = taskOwner();
  const args = process.argv.slice(2);
  for (let attempt = 0; attempt < 16; attempt++) {
    const hash = readRef();
    const queue = readQueue(hash);
    const previousHead = queue[0];
    if (change(queue, owner, args) && !save(hash, queue)) continue;
    // The HEAD read must fall inside the lifetime of the generation we checked.
    if (args[0] === "check" && readRef() !== hash) continue;
    const index = queue.findIndex((entry) => entry.owner === owner);
    const head = queue[0] ?? null;
    return {
      v: 1,
      queue,
      head,
      mine: queue[index] ?? null,
      position: index < 0 ? null : index + 1,
      predecessor: queue[index - 1] ?? null,
      next: previousHead && head !== previousHead ? head : null,
    };
  }
  throw new Error("Landing queue busy. Check status and retry.");
}

if (import.meta.main) {
  try {
    console.log(JSON.stringify(main()));
  } catch (error) {
    console.error("landing-queue:", error instanceof Error ? error.message : error);
    process.exitCode = 1;
  }
}
