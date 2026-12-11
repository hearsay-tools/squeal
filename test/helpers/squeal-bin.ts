/*
 * Spec 032 D6: the argv prefix that starts the CLI in a process of its own.
 * By default Node runs `script`; with `SQUEAL_BIN` set, that executable
 * runs instead, so a test that spawns the CLI can run a binary built
 * elsewhere (the Rust `squeal`, or a wrapper around a bundle). The four
 * spawn sites of D6 take their prefix from here.
 */

/** The executable `SQUEAL_BIN` names, or `undefined` when it is unset or empty. */
export function squealBin(env: NodeJS.ProcessEnv = process.env): string | undefined {
  const bin = env.SQUEAL_BIN;
  return bin === undefined || bin === "" ? undefined : bin;
}

/**
 * `[node, ...nodeArgs, script]`, or `[$SQUEAL_BIN]` when it is set: a
 * binary takes no Node flags and no script. Append the CLI's arguments.
 */
export function squealArgv(
  script: string,
  nodeArgs: readonly string[] = [],
  env: NodeJS.ProcessEnv = process.env,
): [string, ...string[]] {
  const bin = squealBin(env);
  return bin === undefined ? [process.execPath, ...nodeArgs, script] : [bin];
}
