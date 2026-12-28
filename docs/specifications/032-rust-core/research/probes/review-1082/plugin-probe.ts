// Execute with pnpm exec tsx from the disposable source checkout.
import assert from 'node:assert/strict';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const root = process.cwd();
const { walkSettings } = await import(pathToFileURL(resolve(root, 'src/runners/vitest/shared-walk.ts')).href);
const { WorktreePaths } = await import(pathToFileURL(resolve(root, 'src/core/fs/worktree-paths.ts')).href);
const plugin = { name: 'review1082-unknown-transform', transform(code: string) { return code; } };
const config = { configFile: false, root, publicDir: false,
  resolve: { alias: [], extensions: ['.js', '.ts'] }, plugins: [plugin] };
const project = { vitest: { version: '5.0.3' }, config: { root }, vite: { config, environments: {} } };
const inputs = { configFiles: new Set<string>() };
assert.equal(walkSettings(project, inputs, new WorktreePaths(root)), undefined,
  'review1082_plugin_rule_refuses_unknown_transform');
console.log('review1082_plugin_rule_refuses_unknown_transform passed');
