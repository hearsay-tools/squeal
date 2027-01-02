/**
 * Bumped when the adapter changes what a result, closure or environment means,
 * so the environment hash re-keys every check of this runner (001 D3, D4).
 * Alone in its file, which the key-format guard exempts (task 001-203), so a
 * bump leaves `KEY_FORMAT_VERSION` and the other runners' keys alone.
 *
 * "2": the environment holds what the preloads loaded at run time (review
 * wave 2, B1), so a pass stored before that was recorded runs once more and
 * records it. "3": the recorder is installed before `--require` preloads too
 * (review wave 2.5, B1), so a pass stored while they went unobserved runs once more. "4": a
 * quoted `--require` in `NODE_OPTIONS` gets the recorder first too (review
 * wave 2.6, B1), so a pass stored while its loads went unobserved runs once more.
 * "5": closures and the environment report their installed packages (task
 * 003-22), and the graph reads `NODE_OPTIONS`' preloads, so keys change shape.
 * "6": a package is taken from the installed path a specifier resolves to, and
 * template imports, `createRequire` and `process.getBuiltinModule` report
 * `module` (task 003-33, review wave 3, B1 and B2), so a pass stored under a
 * key that missed a package runs once more. "7": a slow project's spawned
 * processes are recorded, and a load whose parent is no module and that is no
 * preload joins the test file rather than the preloads (rows 003-37, 004-19),
 * so a pass stored while those loads went unkeyed runs once more. "8": a load
 * with no loaded parent that a preload made before the process's entry point,
 * a preload's `createRequire`, joins the preloads rather than every test file
 * (row 003-39, 004 review S1), so observed keys change shape. "9": only the
 * test file's own process marks that phase, never a worker thread or a
 * process the test spawns (row 003-40, 004 re-review S2, S3), so what they
 * load before their entry joins the test file rather than the environment.
 * "10": the core keeps what runs loaded (spec 016 D4): a git-ignored load
 * stays unless the run created or removed one of its directories, which the
 * recorder now records, and module loads key whatever
 * `observe.runtimeInputs` says, so what is kept changes (the human,
 * 2026-10-25). "11": a run whose log folder is removed or made again during
 * the run stores nothing, where earlier releases stored a completed file
 * without the loads its removed graphs held (row 018-38, review 0.1.449 B1;
 * the human, 2026-11-12: "A: raise version"). "12": the module recorder is in
 * every project's `NODE_OPTIONS`, as Vitest's is, so what a process a test
 * spawns loads keys the test file (row 020-36, spec 020 D12.6 as amended
 * 2026-11-12; the human: "Record them"), where only a slow project's did, so a
 * pass stored while a child's loads went unkeyed runs once more. "13": a
 * failing `mkdtemp` or `open` that the test forgot to await fails the test, as
 * it does without Squeal, where a pass was stored (row 032-590; the human,
 * 2026-12-24: "Drop them once").
 * "14": a computed folder require records its manifest and earlier file
 * choices. Results stored without those inputs run once more (032-909).
 * "15": the recorder names what is in a folder that a test copies or moves, so a pass stored
 * without these inputs runs once more (032-1424).
 */
export const NODE_TEST_ADAPTER_VERSION = "15";
