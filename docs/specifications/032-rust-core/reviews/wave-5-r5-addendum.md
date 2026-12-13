# Wave 5 R5 verdict addendum

**PASS c9194a9b3716972a527575d4b6fb5c07f727a00b** under D14 at `7b9b6fd620`. Zero remaining Wave 5 blockers. `git rev-parse 5b0f44f273^ origin/cand/032w5r5` returned this SHA twice.

The [original R5 FAIL](wave-5-r5.md) stands on its original scope. D14 defers only B1 to #379: with runtime observation off, a test can read a temporary value and report a stale pass when an ignored patch behind a symlink is replaced after selection and the replacement changes and reverts through a visible hard link. **Not fixed.** Triage owns timing relative to cutover.

Edits through hard links to the original patch remain in scope. On both Node pairings, both write spellings went stale with no states or transitions, queued and retried to failure at the original key. A late link to the original inode also went stale. Distinct-inode and no-op controls stayed clear.

R5 evidence and limits only. No new audit, tests or CI check. The coordinator handles the CI timeout separately.
