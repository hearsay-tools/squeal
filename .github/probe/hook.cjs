// Rows of every commit of the stable daemon's Node connections.
const {DatabaseSync, StatementSync} = require('node:sqlite'), fs = require('node:fs');
const exec = DatabaseSync.prototype.exec, seen = new WeakMap();
DatabaseSync.prototype.exec = function (sql, ...rest) {
  const result = exec.call(this, sql, ...rest);
  if (/commit/i.test(sql) && process.env.PROBE_ROWS) {
    const now = this.prepare('select total_changes() n').get().n, rows = now - (seen.get(this) || 0);
    seen.set(this, now);
    if (rows) fs.appendFileSync(process.env.PROBE_ROWS, `${Date.now() / 1000} rows ${rows} stable\n`);
  }
  return result;
};
