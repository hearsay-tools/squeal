# Row 011-443 worker notes

- Pending discovery lives in `src/cli/named-discovery.ts` (progress, adds, text). `selectNamedFiles` marks
  unmatched paths `pending-discovery` while `NamedSelection.unlisted` holds them; a new test-named file in an
  unlisted revision (`unlistedTestFile`, `retry-unlisted.ts`) never reads its readers.
- `standing.ts`/`unknown-files.ts` (`keyedUnlisted`): a keyed file with no result, keyed after the refined
  revision while the runner part is pending, reads the `unlisted` standing, not never-run.
- Dormant remote: the snapshot now applies `withUnlisted`, so `complete` is false; `partialLine` prints the
  dormant unknown line with the wake command; `selectionResult` gives `unlisted` for an `unmatched` outcome
  whose paths are pending discovery.
- Skill text: applied by the coordinator with the 0.1.677 build.
- Exit 0 for a dormant `status <path>` was not reproduced on 02da202785: both a live daemon and none gave exit 3.
