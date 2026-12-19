import { runnerHostCommand } from "./runner-host.js";

// Rust owns non-JavaScript runners. Keep the existing command and protocol for JS.
const [command, ...args] = process.argv.slice(2);
if (command !== "runner-host" || args[2] === "pytest") {
  process.stderr.write("expected runner-host <root> --runner <vitest|jest|node-test>\n");
  process.exitCode = 2;
} else {
  process.exitCode = await runnerHostCommand(args, {
    stdout: (text) => process.stdout.write(text),
    stderr: (text) => process.stderr.write(text),
  });
}
