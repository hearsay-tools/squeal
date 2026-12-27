# Row 1039 review invariants

1. A refused checkpoint starts no checkpoint or forced dispatch. A replay must
   never credit a run started before its accepted selection.
2. One caller has one deadline across all listings and admission attempts.
3. Every verdict covers exactly the current listed files and their current
   contents. An unknown result must remain a no-verdict answer.
4. A changed fast-lane policy invalidates the caller's selection. An all-files
   request follows new, removed and re-keyed files.
5. Other commands keep their previous terminal handling of Invalid refusals.

The probe logs command output, raw stored per-file facts, daemon-only execution
counts, content hashes, and independently executed per-file values. A comparison
is successful only when these values agree, or the CLI explicitly gives no verdict.
