import { type ChildProcess, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { shellQuote } from "../core/runner-host/remote/ssh.js";
import type { ExecSshTarget } from "../core/types/daemon.js";
import { type NotRun, runChild } from "./held-process.js";

/*
 * Spec 030 D3.4 (row 030-04): a remote `squeal exec` command runs over the
 * user's own `ssh`, on the daemon's shared connection (its `ControlPath`
 * among the target's `args`), in the remote tree with the remote install's
 * `PATH` first. `-t` only when this stdin is a terminal; never a prompt.
 *
 * Signals: `sshd` starts the remote shell as a session and group leader, so
 * its pid, written to a file in the tree's `tmp/` (which `exec-end`'s sweep
 * empties), names the command's process group. SIGINT, SIGTERM and SIGHUP
 * here are sent there through a second `ssh` on the same connection; when
 * that cannot reach it, the local `ssh` gets the signal instead. The shell
 * traps the three signals with a handler (reset for the command), so it
 * outlives the command and exits with its status, `128 + n` for signal `n`,
 * which `ssh` passes on.
 */

/** What the command line on the remote needs. */
export interface RemoteCommand {
  readonly ssh: ExecSshTarget;
  readonly treeRoot: string;
  readonly envPath: string;
  /** The hold's token: names the pid file. */
  readonly token: string;
  readonly command: readonly string[];
  /** Whether this stdin is a terminal; default `process.stdin.isTTY`. */
  readonly tty?: boolean;
}

/** The pid file of `token`'s remote shell, relative to the tree's root. */
export function pidFile(token: string): string {
  const id = createHash("sha256").update(token).digest("hex").slice(0, 16);
  return `../tmp/squeal-exec-${id}.pid`;
}

/** The POSIX shell script the remote runs: into the tree, its `PATH` first, its pid written, the command. */
export function remoteScript(command: RemoteCommand): string {
  const pid = pidFile(command.token);
  return [
    `cd ${shellQuote(command.treeRoot)} || exit 126`,
    `mkdir -p ../tmp && echo $$ > ${shellQuote(pid)}`,
    `PATH=${shellQuote(command.envPath)}:"$PATH"; export PATH`,
    "trap : INT TERM HUP",
    command.command.map(shellQuote).join(" "),
  ].join("\n");
}

/** `ssh`'s arguments: a terminal only for a terminal, the target's flags, then `sh -c <script>`. */
export function remoteArgs(command: RemoteCommand): string[] {
  const tty = command.tty ?? process.stdin.isTTY === true;
  return [
    tty ? "-t" : "-T",
    "-o",
    "BatchMode=yes",
    ...command.ssh.args,
    command.ssh.destination,
    `exec sh -c ${shellQuote(remoteScript(command))}`,
  ];
}

/** The one-shot command that sends `signal` to the remote command's process group. */
export function killArgs(command: RemoteCommand, signal: NodeJS.Signals): string[] {
  const name = signal.replace(/^SIG/, "");
  const script = `cd ${shellQuote(command.treeRoot)} && kill -s ${name} -- "-$(cat ${shellQuote(pidFile(command.token))})"`;
  return ["-T", "-o", "BatchMode=yes", ...command.ssh.args, command.ssh.destination, script];
}

/**
 * Runs the command on the remote with the inherited stdio; resolves with
 * `ssh`'s exit code (the remote command's, 255 when `ssh` itself failed),
 * `128 + n` when `ssh` died of signal `n`, or why `ssh` could not start.
 */
export function runRemote(
  command: RemoteCommand,
  spawned: (child: ChildProcess) => void = () => {},
): Promise<number | NotRun> {
  const program = command.ssh.ssh ?? "ssh";
  return runChild(program, remoteArgs(command), { stdio: "inherit" }, spawned, (child, signal) =>
    forward(program, command, child, signal),
  );
}

function forward(
  program: string,
  command: RemoteCommand,
  child: ChildProcess,
  signal: NodeJS.Signals,
): void {
  const kill = spawn(program, killArgs(command, signal), { stdio: "ignore" });
  const fallback = () => {
    if (child.exitCode === null && child.signalCode === null) child.kill(signal);
  };
  kill.once("error", fallback);
  kill.once("exit", (code) => {
    if (code !== 0) fallback();
  });
}
