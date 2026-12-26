import assert from "node:assert/strict";
import { Assertions } from "./assertions.js";
import { readForm } from "./facts.js";
import { type Plan, plans } from "./plan.js";
import { accepted } from "./verdicts.js";

/** Never trust the facts for the matrix, expected outcomes, or list of permitted failures. */
export function judge(raw: unknown, expected: readonly Plan[] = plans()) {
  assert(Array.isArray(raw), "expected an array of forms");
  assert.equal(raw.length, expected.length, "wrong form count");
  const forms = expected.map(({ id, scenario, pack, steps, tests, known }, i) => {
    const score = new Assertions(tests);
    const form = readForm(raw[i]);
    assert.equal(form.id, id, `expected form ${id}`);
    assert.equal(form.steps.length, steps.length, `${id}: wrong step count`);
    for (const [index, op] of steps.entries()) {
      try {
        score.score(op, form.steps[index]);
      } catch (error) {
        throw new Error(`${id} step ${op.at}: ${String(error)}`, { cause: error });
      }
    }
    for (const error of form.errors) score.error(error);
    return { id, ...score.played(scenario, pack, known ?? undefined) };
  });
  return { accepted: forms.every((f) => accepted(f.verdict)), forms };
}
