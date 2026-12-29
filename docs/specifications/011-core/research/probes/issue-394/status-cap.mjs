// Throwaway source-seam probe. No daemon, database, network or test runner.
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const source = readFileSync('src/core/status/unknown-files.ts', 'utf8');
const start = source.indexOf('export function unknownTestFilesOf(');
const end = source.indexOf('/** Each test file', start);
const actualFunction = stripTypeScriptTypes(source.slice(start, end).replace('export ', ''));
const context = {
  UNKNOWN_FILES_LISTED: Number(source.match(/UNKNOWN_FILES_LISTED = (\d+)/)[1]),
  testFileId: (ref) => ref.path,
  NO_STATES: { count: 0, validity: { pending: 0, unknown: 0 } },
  // Only dependencies unrelated to enumeration are stubbed.
  checksByFile: () => new Map(),
  unknownReasons: () => ({ ofCounted: (row) => ({
    testFile: row.testFile, reason: 'synthetic unknown', ran: false, samples: [],
  }) }),
};
const select = runInNewContext(`${actualFunction}; unknownTestFilesOf`, context);
const jsonSource = stripTypeScriptTypes(readFileSync('src/cli/status-json.ts', 'utf8'))
  .replace('export function statusSnapshotJson', 'function statusSnapshotJson');
const json = runInNewContext(`${jsonSource}; statusSnapshotJson`);
const outcomes = [];
for (const count of [20, 21, 515, 1941]) {
  const keys = Array.from({ length: count }, (_, n) => ({
    testFile: { project: '', path: `test/${String(n).padStart(4, '0')}.test.ts` },
    key: null, pending: null,
  }));
  const unknown = select({}, 'synthetic', { files: new Map(), notable: [] }, keys);
  const result = json({ available: true, daemonNotes: [], ...unknown });
  outcomes.push({ input: count, snapshotTotal: unknown.unknownTestFiles.total,
    snapshotListed: unknown.unknownTestFiles.files.length,
    jsonListed: result.unknownTestFiles.files.length });
}
console.log(JSON.stringify({ kind: 'source-seam; mocked reason lookup only', outcomes }, null, 2));
