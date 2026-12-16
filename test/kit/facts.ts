import assert from "node:assert/strict";

// The journal supplies observations, never assertions or gaps. Decode exact records so a
// missing false, an extra reader, or an unrecognised error cannot silently pass.
type Read<T> = (raw: unknown) => T;
function record<T>(fields: { [K in keyof T]: Read<T[K]> }): Read<T> {
  return (raw) => {
    assert(raw && typeof raw === "object" && !Array.isArray(raw), "expected a fact object");
    const keys = Object.keys(fields) as (keyof T & string)[];
    assert.deepEqual(Object.keys(raw).sort(), keys.sort(), "wrong fact fields");
    const result = {} as T;
    for (const key of keys) result[key] = fields[key](Reflect.get(raw, key));
    return result;
  };
}
function array<T>(read: Read<T>) {
  return (raw: unknown) => {
    assert(Array.isArray(raw), "expected a fact array");
    return raw.map(read);
  };
}
function nullable<T>(read: Read<T>) {
  return (raw: unknown) => (raw === null ? null : read(raw));
}
function oneOf<const T extends string>(...allowed: T[]) {
  return (raw: unknown) => {
    assert(
      allowed.some((a) => a === raw),
      `expected one of ${allowed}`,
    );
    return raw as T;
  };
}
function text(raw: unknown) {
  assert(typeof raw === "string", "expected text");
  return raw;
}
function flag(raw: unknown) {
  assert(typeof raw === "boolean", "expected a boolean");
  return raw;
}
const base = {
  at: (raw: unknown) => {
    assert(typeof raw === "number");
    return raw;
  },
  tree: text,
  kind: text,
};
const closure = { path: text, held: flag, keyed: flag };
export const readForm = record({ id: text, errors: array(text), steps: array((step) => step) });
export const readSwitch = record(base);
export const readOpen = record({ ...base, listed: array(text) });
export const readClosure = record({
  ...base,
  readers: array(record({ ...closure, listed: flag })),
});
export const readEdit = record({
  ...base,
  sameStat: nullable(flag),
  readers: array(
    record({
      ...closure,
      affected: oneOf("direct", "transitive", "none"),
      imports: array(record({ from: text, name: text })),
      recreated: flag,
      environment: flag,
      marked: flag,
    }),
  ),
});
export const readRun = record({
  ...base,
  end: oneOf("completed", "crashed", "timed-out"),
  cut: nullable(
    record({
      wait: oneOf("cut", "ended", "waited"),
      signal: nullable(text),
      stop: flag,
    }),
  ),
  files: array(
    record({
      path: text,
      completed: flag,
      fileError: flag,
      observed: array(text),
      results: array(record({ fullName: text, outcome: oneOf("pass", "fail", "skip") })),
    }),
  ),
});
export type Run = ReturnType<typeof readRun>;
export type Edit = ReturnType<typeof readEdit>;
