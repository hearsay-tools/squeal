// The source text of what the CI hooks wrap (row 018-107 (c)). A wrapper is a
// function of its own, so `Function.prototype.toString` would show the
// wrapper's text, and code that reads a function's parameters from its text
// (a test of which `fs` arguments are paths) would see `(...args)` where it
// sees `(target, path, type)` unrecorded. So the hooks register each wrapper
// with what it wraps (`keepSource`), and `Function.prototype.toString`, once
// per thread, answers for a wrapper with the text of what it wraps. It is a
// `Proxy` of the original, so it reads as native itself and throws as the
// original does; every other function's text is the original's answer.
"use strict";

const SOURCES = Symbol.for("squeal.ci.sources");

/** The wrappers of this thread, each to what it wraps; `toString` answering for them, once. */
function sources() {
  const known = globalThis[SOURCES];
  if (known instanceof WeakMap) return known;
  const map = new WeakMap();
  Object.defineProperty(globalThis, SOURCES, { value: map, configurable: true });
  const original = Function.prototype.toString;
  const answering = new Proxy(original, {
    apply: (target, self, args) => Reflect.apply(target, map.get(self) ?? self, args),
  });
  map.set(answering, original);
  Function.prototype.toString = answering;
  return map;
}

/** `wrapped`'s text is `fn`'s from now on (what `fn` wraps, when it is a wrapper itself). */
function keepSource(wrapped, fn) {
  try {
    const map = sources();
    map.set(wrapped, map.get(fn) ?? fn);
  } catch {}
}

module.exports = { keepSource };
