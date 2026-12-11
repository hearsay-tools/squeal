import { readFileSync } from "node:fs";
import { greet } from "./lib.mjs";
process.stdout.write(greet(JSON.parse(readFileSync(new URL("./config.json", import.meta.url), "utf8")).x + "\n"));
