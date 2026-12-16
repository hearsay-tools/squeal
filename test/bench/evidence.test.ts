import { DatabaseSync } from "node:sqlite";
import { expect, it } from "vitest";

const { integrity, checkEvidence } = await import("../../bench/evidence.mjs" as string);
const good = {
  revision: 3,
  statusRevision: 3,
  files: 500,
  current: 500,
  checks: 3500,
  sources: 501,
  counts: 501,
  complexity: 501,
  crap: 501,
  uncovered: 501,
  manifests: 500,
  parts: 501,
  lint: 501,
  inherited: 500,
  executed: 0,
};
const cell = { files: 500, profile: "oxlint" };
it("requires current keys and analysis, including a real warm hit on every file", () => {
  expect(checkEvidence(good, cell, true)).toEqual([]);
  for (const key of [
    "current",
    "checks",
    "counts",
    "manifests",
    "parts",
    "lint",
    "statusRevision",
    "inherited",
    "executed",
  ])
    expect(checkEvidence({ ...good, [key]: 1 }, cell, true), key).not.toEqual([]);
});
it("runs foreign_key_check even when integrity_check is ok", () => {
  const db = new DatabaseSync(":memory:");
  try {
    db.exec(
      "PRAGMA foreign_keys=off; CREATE TABLE p(id INTEGER PRIMARY KEY); CREATE TABLE c(id INTEGER REFERENCES p); INSERT INTO c VALUES(1)",
    );
    expect(integrity(db)).toEqual({ ok: false, integrity: ["ok"], foreignKeys: 1 });
  } finally {
    db.close();
  }
});
