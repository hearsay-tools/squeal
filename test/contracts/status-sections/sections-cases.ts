import type { CaseGroup } from "./case.js";
import { codeCases } from "./sections-code.js";
import { filesCases } from "./sections-files.js";
import { metaCases } from "./sections-meta.js";

/* Row 032-14: notes, daemon notes, remote, containers, listingFailed, runtime files, unknown test files, code. */
export const sectionsGroup: CaseGroup = {
  group: "sections",
  kinds: [
    "notes",
    "daemonNotes",
    "remote",
    "containers",
    "listingFailed",
    "runtimeFiles",
    "unknownTestFiles",
    "code",
  ],
  cases: async () => [...(await metaCases()), ...(await filesCases()), ...(await codeCases())],
};
