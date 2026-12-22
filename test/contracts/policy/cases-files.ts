import { json, type PolicyCase, text } from "./generate.js";

/*
 * Row 032-11: the file's states (missing, a directory, unreadable, a symlink
 * loop, not JSON, not an object), real `JSON.parse` failures at several
 * positions, and the two sections that read more than the file:
 * `ignoredConfig` and `vitestExcluded`.
 */

const LONG = `{\n  "complexity": {\n    "threshold": 12,\n    "include": ["src/**"]\n  },\n  "stop": { "waitMs": 100 }\n}\n`;

/** Text that `JSON.parse` refuses, or takes in a way worth pinning. */
const TEXTS: readonly (readonly [string, string])[] = [
  ["empty", ""],
  ["whitespace only", " \n\t "],
  ["an open brace", "{"],
  ["a comma for a key", "{,"],
  ["a trailing comma in an object", '{"stop": {"waitMs": 1,}}'],
  ["a trailing comma in an array", '{"env": {"allowlist": ["A",]}}'],
  ["an unquoted key", "{stop: {}}"],
  ["single quotes", "{'stop': {}}"],
  ["a missing colon", '{"stop" {}}'],
  ["a missing comma", '{"stop": {} "node": "project"}'],
  ["a missing bracket", '{"inputs": ["a" "b"]}'],
  ["a leading zero", '{"runner": {"nice": 01}}'],
  ["a lone minus", '{"runner": {"nice": -}}'],
  ["a bare fraction", '{"runner": {"nice": 1.}}'],
  ["a bare exponent", '{"runner": {"nice": 1e}}'],
  ["an unterminated string", '{"node": "proj'],
  ["a raw tab in a string", '{"node": "pro\tject"}'],
  ["a bad escape", '{"node": "\\x"}'],
  ["a bad unicode escape", '{"node": "\\u12g4"}'],
  ["a backslash at the end", '{"node": "\\'],
  ["a short literal", '{"interrupt": {"onRegression": tru}}'],
  ["a misspelt literal", '{"interrupt": {"onRegression": nulx}}'],
  ["a second value", "{} {}"],
  ["a comment", "// settings\n{}"],
  ["NaN", "NaN"],
  ["an error in the middle of a long file", LONG.replace('"threshold": 12,', '"threshold": 12;')],
  ["an error near the start of a long file", LONG.replace('{\n  "complexity"', "{\n  complexity")],
  [
    "an error near the end of a long file",
    LONG.replace('"waitMs": 100 }\n}', '"waitMs": 100 }\n}}'),
  ],
  ["CRLF lines", '{\r\n  "stop": {\r\n    "waitMs": x\r\n  }\r\n}'],
  ["CR lines", '{\r"stop":\r 5,\r}'],
  ["a byte order mark", '﻿{"node": "session"}'],
  ["an emoji where a value goes", '{"node": 😀}'],
  ["an astral character before the error", '{"node😀": 1 x}'],
  ["a lone surrogate escape in a key", '{"\\ud800": 1, "node": "\\udc00"}'],
  ["an escaped key", '{"\\u006eode": "session", "stop": {"wait\\u004ds": 7}}'],
  ["a repeated key", '{"stop": {"waitMs": 1}, "stop": {"maxHolds": 2}}'],
  ["a number beyond the double range", '{"stop": {"waitMs": 1e400}}'],
  ["a big integer", '{"stop": {"maxHolds": 9007199254740993}}'],
  ["negative zero", '{"stop": {"waitMs": -0}, "runner": {"nice": -0.0}}'],
  ["an array", "[]"],
  ["an array of an object", '[{"stop": {}}]'],
  ["a string", '"squeal"'],
  ["a lone surrogate string", '"\\ud83d"'],
  ["null", "null"],
  ["a number", "5"],
  ["true", "true"],
];

const BYTES: readonly (readonly [string, string])[] = [
  ["invalid UTF-8 in a string", Buffer.from('{"node": "\xff"}', "latin1").toString("hex")],
  ["invalid UTF-8 for a token", Buffer.from('{"stop": \xc3\x28}', "latin1").toString("hex")],
  ["a truncated UTF-8 sequence in a key", Buffer.from('{"\xe2\x82": 1}', "latin1").toString("hex")],
];

const OWN = "0.1.800";
const UNKNOWN = json({ typo: 1, stop: { typo: true } });
const RUNTIME = json({ runtimeFiles: [{ project: "p", tests: ["t"], paths: ["data/x"] }] });
const BOTH = json({ typo: 1, runtimeFiles: [{ project: "p", tests: ["t"], paths: ["x"] }] });

const IGNORED: readonly (readonly [string, PolicyCase["file"], string | null])[] = [
  ["unknown keys, no daemon", UNKNOWN, null],
  ["unknown keys, this version's daemon", UNKNOWN, OWN],
  ["unknown keys, another daemon", UNKNOWN, "0.1.900"],
  ["runtimeFiles, an older daemon", RUNTIME, "0.1.368"],
  ["runtimeFiles, the daemon that added it", RUNTIME, "0.1.369"],
  ["runtimeFiles, a newer daemon", RUNTIME, "0.2.0"],
  ["runtimeFiles, a daemon of no version", RUNTIME, "dev"],
  ["runtimeFiles, a daemon of leading zeros", RUNTIME, "0.01.0368"],
  ["runtimeFiles, no daemon", RUNTIME, null],
  ["runtimeFiles all left out, an older daemon", json({ runtimeFiles: [5] }), "0.1.1"],
  ["the defaults, an older daemon", json({}), "0.1.1"],
  ["unknown keys and runtimeFiles, an older daemon", BOTH, "0.0.9"],
  ["not JSON, an older daemon", text("{"), "0.1.1"],
  ["a missing file, another daemon", { kind: "missing" }, "0.1.900"],
];

const VITEST = { vitest: { excludeProjects: ["e2e"], exclude: ["dist/**"] } };
const WITH_NODE = { ...VITEST, nodeTest: [{ name: "unit", include: ["t/**"] }] };
const manifest = (value: unknown) => JSON.stringify(value);

const EXCLUDED: readonly (readonly [string, unknown, Readonly<Record<string, string | null>>])[] = [
  ["no vitest keys", {}, {}],
  ["excludeProjects only", { vitest: { excludeProjects: ["e2e"] } }, {}],
  ["exclude only", { vitest: { exclude: ["dist/**"] } }, {}],
  ["both", VITEST, {}],
  ["both, a bad exclude glob", { vitest: { excludeProjects: ["a"], exclude: ["[b-a]"] } }, {}],
  ["nodeTest and no Vitest", WITH_NODE, {}],
  ["nodeTest and vitest.config.ts", WITH_NODE, { "vitest.config.ts": "" }],
  // Rust takes a Vite config only when it names Vitest (003 D7 as amended 2026-12-22, #381).
  [
    "nodeTest and vite.config.mjs that names vitest",
    WITH_NODE,
    { "vite.config.mjs": 'import "vitest/config";' },
  ],
  ["nodeTest and vitest.workspace.cts", WITH_NODE, { "vitest.workspace.cts": "" }],
  ["nodeTest and vitest.projects.js", WITH_NODE, { "vitest.projects.js": "" }],
  ["nodeTest and vitest.config.json", WITH_NODE, { "vitest.config.json": "" }],
  ["nodeTest and vite.config.d.ts", WITH_NODE, { "vite.config.d.ts": "" }],
  ["nodeTest and a vitest.config.ts directory", WITH_NODE, { "vitest.config.ts": null }],
  [
    "nodeTest and vitest in devDependencies",
    WITH_NODE,
    { "package.json": manifest({ devDependencies: { vitest: "^3" } }) },
  ],
  [
    "nodeTest and vitest in dependencies",
    WITH_NODE,
    { "package.json": manifest({ dependencies: { vitest: "^3" } }) },
  ],
  [
    "nodeTest and vitest in peerDependencies",
    WITH_NODE,
    { "package.json": manifest({ peerDependencies: { vitest: "^3" } }) },
  ],
  ["nodeTest and a manifest that is no JSON", WITH_NODE, { "package.json": "{ vitest" }],
  [
    "nodeTest and dependencies that are a list",
    WITH_NODE,
    { "package.json": manifest({ dependencies: ["vitest"] }) },
  ],
  ["nodeTest and a package.json directory", WITH_NODE, { "package.json": null }],
  ["nodeTest all left out", { ...VITEST, nodeTest: [5] }, {}],
];

export function fileCases(): PolicyCase[] {
  const load = (name: string, file: PolicyCase["file"]): PolicyCase => ({
    kind: "load",
    name,
    file,
  });
  return [
    load("a missing file", { kind: "missing" }),
    load("a directory in its place", { kind: "directory" }),
    load("an unreadable file", { kind: "unreadable", text: '{"node": "session"}' }),
    load("a symlink to itself", { kind: "loop" }),
    ...TEXTS.map(([name, raw]) => load(name, text(raw))),
    ...BYTES.map(([name, hex]) => load(name, { kind: "bytes", hex })),
    ...IGNORED.map(
      ([name, file, daemon]): PolicyCase => ({
        kind: "ignoredConfig",
        name,
        file,
        daemon,
        own: OWN,
      }),
    ),
    ...EXCLUDED.map(
      ([name, value, files]): PolicyCase => ({
        kind: "vitestExcluded",
        name,
        file: json(value),
        files,
      }),
    ),
  ];
}
