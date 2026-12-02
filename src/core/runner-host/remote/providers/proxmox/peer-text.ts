/*
 * Review 0.1.740 B1 (row 026-100): what a proxied Proxmox call may print.
 * Through a proxy, the answer may come from the proxy itself, and an
 * inspecting proxy can reflect its own credential or a token it injected,
 * which this process never knew and so cannot redact. On a proxied call no
 * text the peer sent reaches an error: not the reason phrase, a JSON
 * `message` or `errors`, a task's id, `exitstatus` or log, nor a
 * transport message. The error keeps the method, the path, the status and
 * the local words below, which callers match to classify a failure.
 */

/** The sentence a proxied error carries in place of Proxmox's own text. */
export const WITHHELD = "Proxmox's text is withheld on proxied calls";

/** A task id as a proxied error names it. */
export const WITHHELD_TASK = "{upid}";

/**
 * The failures callers tell apart by Proxmox's text, each as this
 * process's own words: the clone and lock races (`isRetryableRace`) and a
 * guest agent that is not running yet (`qemuAgentInterfaces`).
 */
const CLASSES: readonly (readonly [RegExp, string])[] = [
  [/already exists/i, "already exists"],
  [/is locked/i, "is locked"],
  [/can't lock file/i, "can't lock file"],
  [/not running/i, "not running"],
];

/** The local words of every class `text` falls in, joined by `; `; empty when none. */
export function classOf(text: string): string {
  return CLASSES.filter(([pattern]) => pattern.test(text))
    .map(([, words]) => words)
    .join("; ");
}

/** `path` with any task id the peer chose replaced, for a proxied error. */
export function shownPath(path: string): string {
  return path.replace(/\/tasks\/[^/?]+/, `/tasks/${WITHHELD_TASK}`);
}
