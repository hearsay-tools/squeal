import { appendNote } from "../../../src/core/notes.js";
import { containersOf, writeContainerSummary } from "../../../src/core/status/container-status.js";
import {
  listingFailedOf,
  readStatusDaemonNotes,
  remoteOf,
  writeRemotePool,
  writeRemoteSummary,
} from "../../../src/core/status/remote-status.js";
import { recoveryNote } from "../../../src/core/status/snapshot.js";
import { META_STORE_RECOVERED } from "../../../src/core/store/open.js";
import type { DaemonLiveness, StatusHeader } from "../../../src/core/types/status.js";
import { type Store, worktreeMetaKey } from "../../../src/core/types/store.js";
import { at, T0, WORKTREE } from "../store/fixture.js";
import type { GoldenCase } from "./case.js";
import { goldenCase, registered } from "./sections-store.js";

/*
 * Row 032-14: `notes`, `daemonNotes`, the remote line, `containers` and
 * `listingFailed`, each from the function `snapshot()` calls. `notes` is
 * built inline in `snapshot()`; the generator makes it as `snapshot()`
 * does, from the worktree's row, its latest revision and `recoveryNote`.
 */

const NONE = () => {};

/** `snapshot()`'s notes, in its order. */
function notesOf(store: Store): string[] {
  const notes: string[] = [];
  if (store.worktrees.get(WORKTREE) === null) {
    notes.push("this worktree is not registered in the store; no daemon has run here");
  }
  if (store.revisions.latest(WORKTREE) === null) {
    notes.push("no revision recorded for this worktree yet");
  }
  const recovered = recoveryNote(store.meta.get(META_STORE_RECOVERED));
  if (recovered !== null) notes.push(recovered);
  return notes;
}

const notes = (name: string, build: (store: Store) => void) =>
  goldenCase(
    "notes",
    name,
    {},
    ({ store }) => build(store),
    ({ store }) => ({ output: notesOf(store) }),
  );

const recovered = (name: string, mark: unknown) =>
  notes(name, (store) => {
    registered(store);
    store.meta.set(META_STORE_RECOVERED, typeof mark === "string" ? mark : JSON.stringify(mark));
  });

async function notesCases(): Promise<GoldenCase[]> {
  return [
    await notes("a store no daemon registered", NONE),
    await notes("registered, no revision yet", (store) => registered(store, 0)),
    await notes("registered with a revision: none", (store) => registered(store)),
    await recovered("recovered by a failed full check", {
      at: T0,
      movedTo: "/var/tmp/store.sqlite.corrupt-1",
      check: "full",
      checkedAt: at(-60),
    }),
    await recovered("recovered: a daemon found it", { at: T0, found: "daemon", markedAt: at(-5) }),
    await recovered("recovered: a hook found it, no mark time", { found: "hook", markedAt: 0 }),
    await recovered("recovered: a start found it", { at: 1.5, found: "start", markedAt: at(1) }),
    await recovered("recovered: a cut-short mark names no finder", { at: T0, found: "unknown" }),
    await recovered("recovered: found null falls to the full check", {
      found: null,
      check: "full",
      checkedAt: at(2),
    }),
    await recovered("recovered: a mark that is not JSON", "not json {"),
    await recovered("recovered: a mark that is JSON null", "null"),
    await recovered("recovered: a mark that is a number", "42"),
    await recovered("recovered: a time no Date holds", { at: 1e300, found: "daemon" }),
    await recovered("recovered: a finder named like a prototype member", { found: "constructor" }),
    await recovered("recovered: movedTo with a lone surrogate", '{"movedTo":"a\\ud800b"}'),
  ];
}

const notesKey = worktreeMetaKey("notes", WORKTREE);

/** A stored notes list, as written, with no note appended through the writer. */
const storedNotes = (store: Store, list: unknown) =>
  store.meta.set(notesKey, typeof list === "string" ? list : JSON.stringify(list));

const daemonNotes = (name: string, build: (store: Store) => void) =>
  goldenCase(
    "daemonNotes",
    name,
    {},
    ({ store }) => {
      registered(store);
      build(store);
    },
    ({ store }) => ({ output: readStatusDaemonNotes(store, WORKTREE) }),
  );

const REASONS: readonly unknown[] = [
  { kind: "remote-unreachable", remote: "lan-1" },
  { kind: "remote-lost", remote: "lan-1", files: 3, why: "socket closed", whenLost: "not-run" },
  { kind: "remote-refused", remote: "lan-1", why: "key format 20" },
  { kind: "pool-full", remote: "s", pool: "local", counts: "2/2", whenFull: "wait" },
  { kind: "pool-full", remote: "s", pool: "local", whenFull: "local" },
  { kind: "unbound", summary: "stack dormant", waitsForLease: true, call: "run" },
  { kind: "not-planned", remote: "lan-1", state: "unreachable", why: "timeout", since: "12:00" },
  { kind: "not-planned", remote: "lan-1", state: "refused", why: "old" },
  { kind: "lane-closed", remote: "lan-1" },
  { container: "x", note: "container backend not ready", kind: "container" },
  { kind: "cancelled", extra: 1 },
  {
    kind: "several",
    reasons: [
      { kind: "remote-unreachable", remote: "a" },
      { kind: "mystery" },
      { kind: "lane-closed", remote: "b" },
    ],
  },
  { kind: "several", reasons: [{ kind: "remote-unreachable", remote: "only" }, 5] },
];

const LEGACY = [
  'remote lan-1 refused (key format 20); not run here (whenLost "not-run")',
  'remote lan-1 unreachable; not run here (whenLost "not-run")',
  'remote lan-1 unreachable during the run of 12 files (socket closed (EPIPE)); not run here (whenLost "not-run"); waits retry once lan-1 reconnects or run squeal retry',
  'remote lan-1 refused: too old; not planned here (whenLost "not-run")',
  'remote lan-1 unreachable since 12:00 (timeout); not planned here (whenLost "not-run")',
  'remote lan-1 not connected (handshake); not planned here (whenLost "not-run")',
  "remote lan-1 unreachable; not run here",
];

async function daemonNotesCases(): Promise<GoldenCase[]> {
  return [
    await daemonNotes("no notes", NONE),
    await daemonNotes("notes through the writer, a coloured one stripped", (store) => {
      appendNote(store, WORKTREE, { at: at(2), revision: null, text: "tier pump stopped" });
      appendNote(store, WORKTREE, {
        at: at(3),
        revision: 1,
        text: "\u001b[31mred\u001b[0m runner",
      });
      appendNote(store, WORKTREE, {
        at: at(4),
        revision: 1,
        text: "stopped 2 processes",
        stopped: { what: "a test left running", commands: ["node a.js", "node b.js"] },
        exitOf: "inc-1",
      });
    }),
    await daemonNotes("topics: the latest of each listed", (store) => {
      for (let i = 0; i < 4; i++) {
        appendNote(store, WORKTREE, { at: at(i), revision: i, text: `env ${i}`, topic: "env:a" });
        appendNote(store, WORKTREE, { at: at(i), revision: i, text: `other ${i}` });
      }
      appendNote(store, WORKTREE, { at: at(9), revision: 3, text: "env b", topic: "env:b" });
    }),
    await daemonNotes("more than twenty: the newest twenty", (store) =>
      storedNotes(
        store,
        Array.from({ length: 25 }, (_, i) => ({ at: at(i), revision: i, text: `note ${i}` })),
      ),
    ),
    await daemonNotes("malformed items left out", (store) =>
      storedNotes(store, [
        5,
        null,
        ["at", 1],
        { at: "1", revision: 1, text: "at a string" },
        { at: 1, text: "no revision" },
        { at: 1, revision: "1", text: "revision a string" },
        { at: 1, revision: null, text: 3 },
        { at: 1.5, revision: 2.5, text: "reals kept", topic: 7, exitOf: 3 },
        { at: 2, revision: 1, text: "bad stop", stopped: { what: "x", commands: ["a", 1] } },
        { at: 3, revision: 1, text: "stop with no what", stopped: { commands: [] } },
        { revision: 1, text: "no at", notRun: { kind: "cancelled" } },
      ]),
    ),
    await daemonNotes("a list that is not an array", (store) => storedNotes(store, { at: 1 })),
    await daemonNotes("a value that is not JSON", (store) => storedNotes(store, "[{")),
    await daemonNotes("each not-run reason a reader knows", (store) =>
      storedNotes(
        store,
        REASONS.map((notRun, i) => ({
          at: at(i),
          revision: 1,
          text: `runner testFiles failed: case ${i}`,
          notRun,
        })),
      ),
    ),
    await daemonNotes("reasons this reader does not know, and null", (store) =>
      storedNotes(store, [
        { at: 1, revision: 1, text: "a", notRun: { kind: "constructor" } },
        {
          at: 2,
          revision: 1,
          text: "b",
          notRun: { kind: "remote-lost", remote: "r", files: "3", why: "w", whenLost: "not-run" },
        },
        {
          at: 3,
          revision: 1,
          text: "c",
          notRun: { kind: "pool-full", remote: "r", pool: "p", counts: 2, whenFull: "wait" },
        },
        { at: 4, revision: 1, text: "runner testFiles failed: x", notRun: null },
        { at: 5, revision: 1, text: "d", notRun: { kind: "several", reasons: [] } },
        { at: 6, revision: 1, text: "e", notRun: ["remote-unreachable"] },
        {
          at: 7,
          revision: 1,
          text: "f",
          notRun: { kind: "not-planned", remote: "r", state: "unreachable", why: "w" },
        },
      ]),
    ),
    await daemonNotes("failed listings of releases before 0.1.684, as sentences", (store) =>
      storedNotes(
        store,
        LEGACY.map((sentence, i) => ({
          at: at(i),
          revision: 1,
          text: `runner testFiles failed: ${sentence}`,
        })),
      ),
    ),
    await daemonNotes("a failed listing's sentence with lone surrogates keeps them", (store) =>
      storedNotes(store, [
        {
          at: 1,
          revision: 1,
          text: 'runner testFiles failed: remote r\ud800 refused: \udc00 no; not planned here (whenLost "not-run")',
        },
      ]),
    ),
    await daemonNotes("a legacy sentence outside a failed listing says nothing", (store) =>
      storedNotes(store, [{ at: 1, revision: 1, text: LEGACY[1] }]),
    ),
    await daemonNotes("a reason stored on a note the topic rule drops", (store) =>
      storedNotes(store, [
        { at: 1, revision: 1, text: "t", topic: "x", notRun: { kind: "cancelled" } },
        { at: 2, revision: 1, text: "t", topic: "x", notRun: { kind: "lane-closed", remote: "z" } },
        { at: 2, revision: 1, text: "t", topic: "x" },
      ]),
    ),
  ];
}

const remote = (name: string, build: (store: Store) => void) =>
  goldenCase(
    "remote",
    name,
    {},
    ({ store }) => {
      registered(store);
      build(store);
    },
    ({ store }) => ({ output: remoteOf(store, WORKTREE) }),
  );

const containers = (name: string, build: (store: Store) => void) =>
  goldenCase(
    "containers",
    name,
    {},
    ({ store }) => {
      registered(store);
      build(store);
    },
    ({ store }) => ({ output: containersOf(store, WORKTREE) }),
  );

async function remoteCases(): Promise<GoldenCase[]> {
  return [
    await remote("no summary", NONE),
    await remote("a pool with no summary says nothing", (store) =>
      writeRemotePool(store, WORKTREE, "lan-1"),
    ),
    await remote("an awake remote", (store) =>
      writeRemoteSummary(store, WORKTREE, "agent37: awake (2 workers)"),
    ),
    await remote("a dormant stack bound to a pool", (store) => {
      writeRemoteSummary(
        store,
        WORKTREE,
        'stack dormant: no pool free (local 2/2); not run until the next code edit or squeal run (whenFull "not-run")',
      );
      writeRemotePool(store, WORKTREE, "local");
    }),
    await remote("dormant in parentheses", (store) =>
      writeRemoteSummary(store, WORKTREE, "agent37 (lan, dormant): starts on first code edit"),
    ),
    await remote("not dormant: two spaces", (store) =>
      writeRemoteSummary(store, WORKTREE, "agent37  dormant: x"),
    ),
    await remote("an emptied summary is gone", (store) => {
      writeRemoteSummary(store, WORKTREE, "agent37: awake");
      writeRemoteSummary(store, WORKTREE, "");
      writeRemotePool(store, WORKTREE, "lan-1");
    }),
    await containers("no container line", NONE),
    await containers("two containers", (store) =>
      writeContainerSummary(
        store,
        WORKTREE,
        "container backend (ready, build-content); container db (building/ready, image-id)",
      ),
    ),
  ];
}

const ALIVE: DaemonLiveness = { state: "alive", lastHeartbeatAt: at(1) };
const DEAD: DaemonLiveness = { state: "down", since: null };

const listing = (
  name: string,
  header: Pick<StatusHeader, "revision" | "testFilesListed">,
  daemon: DaemonLiveness,
  list: unknown,
) =>
  goldenCase(
    "listingFailed",
    name,
    {},
    ({ store }) => {
      registered(store);
      storedNotes(store, list);
    },
    ({ store }) => ({
      input: { header, daemon: daemon.state },
      output: listingFailedOf(readStatusDaemonNotes(store, WORKTREE), header, daemon),
    }),
  );

const FAILED = [
  { at: 1, revision: 1, text: "runner testFiles failed: old", notRun: { kind: "cancelled" } },
  { at: 2, revision: 2, text: "other note" },
  {
    at: 3,
    revision: 2,
    text: "runner testFiles failed: remote lan-1 refused (old)",
    notRun: { kind: "remote-refused", remote: "lan-1", why: "old" },
  },
  { at: 4, revision: 2, text: "later note" },
];

async function listingCases(): Promise<GoldenCase[]> {
  const unlisted = { revision: 2, testFilesListed: false };
  return [
    await listing("the latest failure at this revision, with its reason", unlisted, ALIVE, FAILED),
    await listing(
      "a failure of an earlier revision",
      { revision: 3, testFilesListed: false },
      ALIVE,
      FAILED,
    ),
    await listing("test files listed", { revision: 2, testFilesListed: true }, ALIVE, FAILED),
    await listing("listing not in the header", { revision: 2 }, ALIVE, FAILED),
    await listing("a stopped daemon", unlisted, DEAD, FAILED),
    await listing("a reason stored as null", unlisted, ALIVE, [
      { at: 1, revision: 2, text: "runner testFiles failed: boom", notRun: null },
    ]),
    await listing("a sentence of a release before 0.1.684", unlisted, ALIVE, [
      {
        at: 1,
        revision: 2,
        text: 'runner testFiles failed: remote lan-1 unreachable; not run here (whenLost "not-run")',
      },
    ]),
    await listing("a note without a revision", { revision: 1, testFilesListed: false }, ALIVE, [
      { at: 1, revision: null, text: "runner testFiles failed: early" },
    ]),
    await listing("no failure noted", unlisted, ALIVE, [{ at: 1, revision: 2, text: "x" }]),
  ];
}

export async function metaCases(): Promise<GoldenCase[]> {
  return [
    ...(await notesCases()),
    ...(await daemonNotesCases()),
    ...(await remoteCases()),
    ...(await listingCases()),
  ];
}
