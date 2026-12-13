import { writeFileSync } from "node:fs";
import { ANTIGRAVITY_TRAITS } from "../../../src/harness/antigravity/traits.js";
import { CLAUDE_CODE_TRAITS } from "../../../src/harness/claude-code/traits.js";
import { CODEX_TRAITS } from "../../../src/harness/codex/traits.js";
import { OPENCODE_TRAITS } from "../../../src/harness/opencode/traits.js";
import { PI_TRAITS } from "../../../src/harness/pi/traits.js";
import type { HookContext } from "../../../src/harness/shared/context.js";
import type { HookDeps } from "../../../src/harness/shared/hook.js";
import { owedOf } from "../../../src/harness/shared/owed.js";
import { primer } from "../../../src/harness/shared/primer.js";
import { registerAtStart } from "../../../src/harness/shared/session.js";
import { changes } from "./changes.js";
import { headers } from "./headers.js";
import { lateCases } from "./late.js";

const traits = {
  claude: CLAUDE_CODE_TRAITS,
  codex: CODEX_TRAITS,
  pi: PI_TRAITS,
  oc: OPENCODE_TRAITS,
  ag: ANTIGRAVITY_TRAITS,
};
const consumer = { sessionId: "s", agentId: "main", worktreeId: "w" };
const cases = [
  ["claude", "startup"],
  ["codex", "resume"],
  ["codex", "compact", true],
  ["claude", "compact"],
  ["pi", "reload", true],
  ["pi", "startup"],
  ["ag", "startup"],
  ["codex", "resume", false, true],
  ["claude", "clear", true],
  ["pi", "reload"],
] as const;

async function start(id: keyof typeof traits, source: string, registered = false, child = false) {
  const command = id === "claude" ? "squeal" : "'/tool box/桜'";
  const deps = { command, harness: traits[id] } as HookDeps;
  let mark: unknown = null;
  let swept = false;
  // Supply lifecycle reads and capture the actual register call; no DB or service.
  const context = {
    consumer,
    store: {
      worktrees: {
        list: () => {
          swept = true;
          return [];
        },
      },
      consumers: { get: () => (registered ? {} : null), list: () => [] },
    },
    delivery: {
      register: (_who: unknown, options: unknown) => {
        mark = options;
        return { consumer, header: { revision: 3 }, knownFailures: [] };
      },
    },
  } as unknown as HookContext;
  const said = await registerAtStart(
    { session_id: "s", ...(child ? { agent_id: "kid" } : {}), source },
    context,
    deps,
    undefined,
  );
  return { kind: "start", id, source, registered, child, command, expected: { swept, mark, said } };
}

export async function vectors() {
  const rows: unknown[] = await Promise.all(
    cases.map(([id, source, registered, child]) => start(id, source, registered, child)),
  );
  for (const [id, harness] of Object.entries(traits)) {
    for (const command of ["squeal", "'path with spaces'", "😀".repeat(620), "x\ud800"]) {
      const deps = { command, harness, unprimedRun: id === "pi" } as HookDeps;
      rows.push({
        kind: "primer",
        id,
        command,
        expected: { text: primer(command, { skill: harness.skill }), owed: owedOf(deps).primer },
      });
    }
  }
  rows.push(...headers(), ...changes(), ...lateCases());
  return `${rows.map((row) => JSON.stringify(row)).join("\n")}\n`;
}

if (import.meta.main) writeFileSync(new URL("./vectors.jsonl", import.meta.url), await vectors());
