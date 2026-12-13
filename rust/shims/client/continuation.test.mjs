import assert from "node:assert/strict";
import test from "node:test";
import { fixture, generation, options, wait } from "./fixture.mjs";
import { createClient } from "./index.mjs";

const next = `w${"4".repeat(32)}`;
for (const replay of [next, wait]) {
  test(`reject a ${replay === next ? "current" : "retired"} wait ID on a later poll`, async (t) => {
    const ids = [wait, next, replay];
    const { facts, requests } = await fixture(t, (socket, _, reply) => {
      socket.end(
        ids.length
          ? reply("pending", ids.shift(), 1)
          : reply("answer", generation, null, ["text", "late"]),
      );
    });
    const result = await createClient(facts).prepare(["wait", 2000], options());
    assert.equal(result.kind, "miss");
    assert.deepEqual(
      requests.slice(1).map((packet) => packet[6][2][4]),
      [
        ["poll", wait],
        ["poll", next],
      ],
    );
  });
}
