// Run only with a project's own Jest 29/30. Mirrors the read-only listing in
// runners/jest/environment.ts. stdout before the last line belongs to the config.
const fs = require("node:fs");
const path = require("node:path");
const { createRequire } = require("node:module");
const [manifest, config, selector] = process.argv.slice(1);
const print = (result) => console.log(`\n${JSON.stringify(result)}`);
const name = (entry) => {
  const display = entry.displayName;
  return String(typeof display === "string" ? display : (display?.name ?? "")).trim();
};
async function probe() {
  let jestConfig;
  try {
    const cli = createRequire(createRequire(manifest).resolve("jest-cli/package.json"));
    createRequire(cli.resolve("@jest/core/package.json")).resolve("jest-runtime/package.json");
    jestConfig = cli.resolve("jest-config/package.json");
  } catch {
    return null; // No complete installation.
  }
  const { readConfig, readInitialOptions } = require(path.dirname(jestConfig));
  const argv = { $0: "jest", _: [], ci: true };
  let { projectConfig: project, globalConfig } = await readConfig(argv, config);
  const projects = Array.isArray(globalConfig.projects) ? globalConfig.projects : [];
  let inline = [];
  if (selector || projects.length) {
    const raw = (await readInitialOptions(config, { skipMultipleConfigError: true })).config;
    const entries = (raw.projects ?? []).filter(
      (e) => e && typeof e === "object" && !Array.isArray(e),
    );
    const names = entries.map(name);
    inline = names.map((n, i) =>
      n && !n.startsWith("#") && names.indexOf(n) === names.lastIndexOf(n) ? n : `#${i}`,
    );
    if (selector) {
      const index = /^#\d+$/.test(selector) ? Number(selector.slice(1)) : inline.indexOf(selector);
      if (!entries[index]) throw new Error(`its Jest config has no inline project ${selector}`);
      const options = { ...entries[index] };
      delete options.projects;
      const base = path.dirname(config);
      options.rootDir = path.resolve(base, (options.rootDir || "").replace(/^<rootDir>/, "."));
      ({ projectConfig: project } = await readConfig(argv, options, true, base));
    }
  }
  const util = require(createRequire(jestConfig).resolve("jest-util"));
  const extensions = new Set(project.moduleFileExtensions.map((e) => `.${e}`));
  const globs = project.testMatch.length ? util.globsToMatcher(project.testMatch) : null;
  const regex = [].concat(project.testRegex || []).map((r) => new RegExp(r));
  const ignored = project.testPathIgnorePatterns.length
    ? new RegExp(project.testPathIgnorePatterns.join("|"))
    : null;
  const paths = new Set();
  function walk(dir) {
    let files;
    try {
      files = fs.readdirSync(dir, { withFileTypes: true });
    } catch {
      return;
    }
    for (const entry of files) {
      if (entry.name === "node_modules" || entry.name === ".git") continue;
      const file = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(file);
      if (!entry.isFile() || !extensions.has(path.extname(file)) || ignored?.test(file)) continue;
      if (globs ? globs(file) : regex.some((r) => r.test(file))) paths.add(file);
    }
  }
  for (const root of project.roots) walk(root);
  return { name: name(project), projects, inline, paths: [...paths].sort() };
}
probe().then(print, (error) => print({ error: String(error?.message ?? error) }));
