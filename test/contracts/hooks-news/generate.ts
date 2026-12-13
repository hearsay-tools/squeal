import { writeFileSync } from "node:fs";
import { vectors } from "./vectors.js";

writeFileSync(new URL("./vectors.jsonl", import.meta.url), vectors());
