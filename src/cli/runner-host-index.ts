import { runnerHostCommand } from "./runner-host.js";

// Keep the existing runner-host command and protocol for all supported runners.
const [command, ...args] = process.argv.slice(2);
if (command !== "runner-host") {
  process.stderr.write("expected runner-host <root> --runner <vitest|jest|node-test|pytest>\n");
  process.exitCode = 2;
} else {
  process.exitCode = await runnerHostCommand(args, {
    stdout: (text) => process.stdout.write(text),
    stderr: (text) => process.stderr.write(text),
  });
}
