import { testCommandDenied } from "../../../src/core/delivery/test-command-denied.js";
import { endTurn, readTurn } from "../../../src/core/delivery/turn.js";
import { omittedTestFilesMetaKey } from "../../../src/core/scheduler/omitted-test-files.js";
import { recordRefinedApplied } from "../../../src/core/scheduler/refined.js";
import { ANTIGRAVITY_TRAITS } from "../../../src/harness/antigravity/traits.js";
import { runHook } from "../../../src/harness/claude-code/hooks.js";
import { CLAUDE_CODE_TRAITS } from "../../../src/harness/claude-code/traits.js";
import { CODEX_TRAITS } from "../../../src/harness/codex/traits.js";
import { OPENCODE_TRAITS } from "../../../src/harness/opencode/traits.js";
import { PI_TRAITS } from "../../../src/harness/pi/traits.js";
import { beforeTool } from "../../../src/harness/shared/before-tool.js";
import { HandOff } from "../../../src/harness/shared/hand-off.js";
import { FILE, recorded, SESSION, squealRepo } from "../../harness/helpers.js";
import { check, setKey } from "../../state/helpers.js";

const traits = {
  claude: CLAUDE_CODE_TRAITS,
  codex: CODEX_TRAITS,
  ag: ANTIGRAVITY_TRAITS,
  pi: PI_TRAITS,
  oc: OPENCODE_TRAITS,
};

// Each run starts idle. Lose the first answer, accept the next, try once more.
async function control(harness: keyof typeof traits, toolName: string, scenario = "pass") {
  const r = squealRepo();
  const { store, worktreeId } = r;
  const deps = { env: {}, ensureDaemon: async () => "alive" as const, now: () => 1_000_000 };
  r.policy({
    testCommand: { denyWhenCurrent: scenario !== "off" },
    interrupt: { onRegression: scenario !== "off" },
    vitest: { exclude: scenario === "exclude" ? ["slow/**"] : [] },
  });
  if (scenario !== "unlisted-count")
    store.meta.set(omittedTestFilesMetaKey(worktreeId), scenario === "omit" ? "1" : "0");
  r.apply(scenario === "fail" ? r.fail() : r.pass());
  if (scenario !== "absent") {
    await runHook("session-start", recorded("session-start", r.root), deps);
    endTurn(store, r.consumer(), [], []);
  }
  if (scenario === "regress" || (scenario === "off" && toolName === "Write")) r.apply(r.fail());
  if (scenario === "first-observed") r.apply(r.fail(check("math > new", FILE)));
  if (scenario === "dead") r.daemon("stale", 1);
  if (scenario === "unrefined") recordRefinedApplied(store, worktreeId, 0);
  if (scenario === "pending") r.confirm();
  if (scenario === "missing")
    setKey(store, "k2", { worktreeId, file: { project: "", path: "new.ts" } });
  const outcomes = [];
  for (const accept of [false, true, true]) {
    const handOff = new HandOff();
    const reason = await beforeTool(
      { session_id: SESSION },
      { root: r.root, commonDir: r.repo.commonDir },
      { ...deps, harness: traits[harness], handOff },
      { toolName, cwd: r.root, command: "npx vitest run" },
    );
    const held = handOff.pending;
    handOff.settle(accept);
    await handOff.sent();
    outcomes.push({
      reason,
      held,
      spent: testCommandDenied(store, r.consumer()),
      turn: readTurn(store, r.consumer()).turn,
    });
  }
  return { harness, toolName, scenario, outcomes };
}

export async function controls() {
  const rows = [];
  for (const scenario of [
    "fail",
    "absent",
    "off",
    "dead",
    "unrefined",
    "omit",
    "unlisted-count",
    "exclude",
    "pending",
    "missing",
  ])
    rows.push(await control("claude", "Bash", scenario));
  for (const harness of Object.keys(traits) as (keyof typeof traits)[]) {
    rows.push(await control(harness, traits[harness].shellTool));
    rows.push(await control(harness, "Read", "regress"));
    for (const edit of traits[harness].editTools)
      rows.push(await control(harness, edit, "regress"));
  }
  rows.push(
    await control("claude", "Write", "off"),
    await control("claude", "Write", "first-observed"),
    await control("claude", "Write", "fail"),
    await control("pi", "bash", "off"),
  );
  return rows;
}
