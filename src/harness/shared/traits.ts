/*
 * What each harness adapter states, once, about its hook moments
 * (`docs/specifications/011-core/research/harness-traits.md`). Shared hook
 * code reads these traits instead of switching on a harness name.
 */

export interface WaitingStop {
  /**
   * Whether the 2 s Stop must find this entry's record before it leaves the
   * required checks to it: `true` when both entries start at once (019-30:
   * Claude Code, Codex); `false` when it always runs after a silent stop, in
   * order (024 D3: Antigravity).
   */
  readonly recorded: boolean;
  /**
   * The key its record keeps the version under, in the worktree's `stopWait`
   * slot. Stored: never renamed.
   */
  readonly recordKey: string;
}

export interface HarnessTraits {
  /**
   * The waiting Stop entry beside the 2 s one; `null` with none (009 D3: Pi;
   * 008: OpenCode): the 2 s Stop then decides the required checks itself,
   * reads no record and waits for none.
   */
  readonly waitingStop: WaitingStop | null;
  /** Row 005-117: a registration's text carries the primer; `false` where the system prompt has it. */
  readonly registrationPrimer: boolean;
  /** Row 005-126: the harness ships the squeal skill the start message sends the agent to. */
  readonly skill: boolean;
  /** The tools that write files: what `interrupt.onRegression` denies once. */
  readonly editTools: ReadonlySet<string>;
  /** The tools that change no file: a batch of only these edited nothing (001-112). */
  readonly readOnlyTools: ReadonlySet<string>;
  /** The shell tool, whose command may be a test command (005 D8). */
  readonly shellTool: string;
  /**
   * Which calls the before-tool step opens the store for: every call, which
   * also resumes an idle turn, or (009 D3, Pi) only an edit or a test command,
   * and only an edit resumes.
   */
  readonly beforeTool: "every-call" | "edits-and-test-commands";
}

/**
 * Declares one harness adapter's traits: freezes the value, supplies no
 * defaults, and throws when any tool appears in both `editTools` and
 * `readOnlyTools`.
 */
export function declareHarnessTraits(traits: HarnessTraits): HarnessTraits {
  for (const tool of traits.editTools) {
    if (traits.readOnlyTools.has(tool)) {
      throw new Error(`Harness trait tool "${tool}" cannot be both an edit and read-only tool`);
    }
  }
  if (traits.waitingStop !== null) Object.freeze(traits.waitingStop);
  return Object.freeze(traits);
}
