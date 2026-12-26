import { describe, expect, it } from "vitest";
import { Together, type Turn } from "../../../src/runners/vitest/together.js";

/* Row 032-994: which calls share a turn of a lane, and what each is told. */

const tick = () => new Promise((resolve) => setImmediate(resolve));

/** A lane that starts each turn when the test says so; `turns` holds the calls each one answered. */
function lane(work: (arg: number) => Promise<string>, stale = async () => false) {
  const together = new Together<number, string>();
  const turns: number[][] = [];
  const waiting: (() => void)[] = [];
  const queue = async (begin: () => Turn<number, string>) => {
    await new Promise<void>((resolve) => waiting.push(resolve));
    const turn = begin();
    while (turn.left > 0) {
      const asked: number[] = [];
      turns.push(asked);
      await turn.answer((arg) => {
        asked.push(arg);
        return work(arg);
      }, stale);
    }
  };
  const next = async () => {
    waiting.shift()?.();
    await tick();
  };
  return { together, turns, next, ask: (arg: number) => together.ask(arg, queue) };
}

describe("vitest adapter: Together (032-994)", () => {
  it("answers in one turn what waits, and in the next what comes once it has begun", async () => {
    const release: (() => void)[] = [];
    const work = (arg: number) =>
      new Promise<string>((resolve) => release.push(() => resolve(`${arg}`)));
    const { turns, next, ask } = lane(work);
    const first = [ask(1), ask(2)];
    await next();
    const second = ask(3);
    expect(turns).toEqual([[1, 2]]);
    for (const go of release.splice(0)) go();
    expect(await Promise.all(first)).toEqual(["1", "2"]);
    await next();
    for (const go of release.splice(0)) go();
    expect(await second).toBe("3");
    expect(turns).toEqual([[1, 2], [3]]);
  });

  it("lets no call overtake another kind of call, and no turn grow past 32", async () => {
    const { together, turns, next, ask } = lane(async (arg) => `${arg}`);
    const asked = [ask(0)];
    together.close();
    for (let i = 1; i <= 33; i++) asked.push(ask(i));
    for (let i = 0; i < 3; i++) await next();
    await Promise.all(asked);
    expect(turns.map((turn) => turn.length)).toEqual([1, 32, 1]);
  });

  it("does again what was stale as it came, but never the first of a turn", async () => {
    let looks = 0;
    const { turns, next, ask } = lane(
      async (arg) => `${arg}`,
      async () => ++looks <= 2,
    );
    const asked = [ask(1), ask(2), ask(3)];
    await next();
    expect(await Promise.all(asked)).toEqual(["1", "2", "3"]);
    expect(turns).toEqual([
      [1, 2, 3],
      [2, 3],
    ]);
  });

  it("tells an error to the call it belongs to, and a turn's to every call of it", async () => {
    const { next, ask } = lane(async (arg) => {
      if (arg === 2) throw new Error("two");
      return `${arg}`;
    });
    const asked = Promise.allSettled([ask(1), ask(2), ask(3)]);
    await next();
    expect(await asked).toMatchObject([
      { value: "1" },
      { reason: new Error("two") },
      { value: "3" },
    ]);
    const failing = new Together<number, string>();
    const queue = async () => {
      await tick();
      throw new Error("no instance");
    };
    const all = await Promise.allSettled([failing.ask(1, queue), failing.ask(2, queue)]);
    expect(all).toMatchObject([
      { reason: new Error("no instance") },
      { reason: new Error("no instance") },
    ]);
  });
});
