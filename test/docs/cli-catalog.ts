/** The CLI comparison and the renderer read the same schema and file (005 D6). */
import { parseReferenceFile, REFERENCE_FILES } from "../../scripts/reference-format.js";

export type { Command as CatalogCommand } from "../../scripts/reference-format.js";

export const CATALOG_FILE = REFERENCE_FILES.commands;
export function parseCatalog(text: string) {
  return parseReferenceFile("commands", text);
}
