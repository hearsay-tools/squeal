import { AT, daemonSide, type Row, runTable, unknownProof } from "./helpers.js";

const rows: readonly Row[] = [
  {
    // W4: status-at-commit-rows.ts:186; proof-green.ts:264
    name: "W4: daemon setup failed",
    side: daemonSide({ setup: { phase: "failed", text: "pnpm install exited 1" } }),
    file: {},
    state: { state: "not run", why: { kind: "setup", text: "pnpm install exited 1" } },
    status: { state: "not run", reason: "setup", setup: "pnpm install exited 1" },
    proof: unknownProof(`the commit daemon's setup at ${AT} failed: pnpm install exited 1`),
  },
  {
    // W5: status-at-commit-rows.ts:127; proof-green.ts:265
    name: "W5: daemon tree changed",
    side: daemonSide({
      setup: { phase: "changed", changed: { path: "package-lock.json", by: "install" } },
    }),
    file: {},
    state: {
      state: "not comparable",
      why: {
        kind: "changed",
        changed: { path: "package-lock.json", by: "install" },
        condition: false,
      },
    },
    status: {
      state: "not comparable",
      reason: "install changed the checkout: package-lock.json",
    },
    proof: unknownProof("install changed the checkout: package-lock.json"),
  },
  {
    // W6: status-at-commit-rows.ts:187; proof-green.ts:251,266
    name: "W6: daemon still setting up",
    side: daemonSide({ setup: { phase: "installing" } }),
    file: {},
    state: { state: "pending", key: "", phase: "setting up" },
    status: { state: "no result", key: "", pending: "setting up" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // W7 (none): status-at-commit-rows.ts:184
    name: "W7: no commit daemon serves commit",
    side: daemonSide({ setup: { phase: "unreached", why: { kind: "none" } } }),
    file: {},
    state: { state: "not determined", why: { kind: "unreached", why: { kind: "none" } } },
    status: { state: "not determined", reason: `no commit daemon serves ${AT}` },
    proof: unknownProof(`no commit daemon serves ${AT}`),
  },
  {
    // W7 (problem, not late): status-at-commit-rows.ts:184; proof-green.ts:255
    name: "W7: commit daemon problem before budget",
    side: daemonSide({
      setup: { phase: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    }),
    file: {},
    state: {
      state: "not determined",
      why: { kind: "unreached", why: { kind: "problem", text: "max commit daemons reached" } },
    },
    status: { state: "not determined", reason: "max commit daemons reached" },
    proof: unknownProof("max commit daemons reached"),
  },
  {
    // W7 (problem, late): status-at-commit-rows.ts:184; proof-green.ts:254-255
    name: "W7: commit daemon problem when late",
    side: daemonSide({
      setup: {
        phase: "unreached",
        why: { kind: "problem", text: "did not answer in 60 s", late: true },
      },
    }),
    file: {},
    state: {
      state: "not determined",
      why: {
        kind: "unreached",
        why: { kind: "problem", text: "did not answer in 60 s", late: true },
      },
    },
    status: { state: "not determined", reason: "did not answer in 60 s" },
    proof: unknownProof("not run (budget)"),
  },
  {
    // W7 (read failed): status-at-commit-rows.ts:184; proof-green.ts:260
    name: "W7: commit daemon read failed",
    side: daemonSide({
      setup: { phase: "unreached", why: { kind: "read failed", detail: "socket closed" } },
    }),
    file: {},
    state: {
      state: "not determined",
      why: { kind: "unreached", why: { kind: "read failed", detail: "socket closed" } },
    },
    status: { state: "not determined", reason: "socket closed" },
    proof: unknownProof(`its commit daemon at ${AT}: socket closed`),
  },
  {
    // W7 (tree read failed): proof-green.ts:291
    name: "W7: commit tree read failed",
    side: daemonSide({
      setup: { phase: "unreached", why: { kind: "tree read failed", detail: "git failed" } },
    }),
    file: {},
    state: {
      state: "not determined",
      why: { kind: "unreached", why: { kind: "tree read failed", detail: "git failed" } },
    },
    status: { state: "not determined", reason: `the commit's tree at ${AT}: git failed` },
    proof: unknownProof(`the commit's tree at ${AT}: git failed`),
  },
  {
    // W7 (budget): proof-green.ts:251,285,290
    name: "W7: daemon unreached due to budget",
    side: daemonSide({ setup: { phase: "unreached", why: { kind: "budget" } } }),
    file: {},
    state: { state: "not determined", why: { kind: "unreached", why: { kind: "budget" } } },
    status: { state: "not determined", reason: `no commit daemon serves ${AT}` },
    proof: unknownProof("not run (budget)"),
  },
];

runTable("commit-side decide: setup", rows);
