// TEMPORARY (032-1054), a measurement: as rust/crates/squeal-store/src/sqltrace.rs.
import { appendFileSync, existsSync, readFileSync } from "node:fs";
import { DatabaseSync, StatementSync } from "node:sqlite";
if (existsSync("/tmp/sqltrace.on")) {
  const write = (kind, ms, rows, text) => {
    const read = /read_bytes: (\d+)/.exec(readFileSync("/proc/self/io", "utf8"))?.[1] ?? 0;
    appendFileSync(
      "/tmp/sqltrace.log",
      `${process.pid}\t${(Date.now() / 1000).toFixed(3)}\t${read}\t${kind}\t${ms.toFixed(1)}\t${rows}\t${text.replace(/\s+/g, " ")}\n`,
    );
  };
  write("mark", 0, 0, `begins: ${process.argv.slice(2, 3).join(" ")}`);
  process.on("exit", () => write("mark", 0, 0, "exits"));
  for (const name of ["all", "get", "run"]) {
    const was = StatementSync.prototype[name];
    StatementSync.prototype[name] = function (...args) {
      const at = performance.now();
      const r = was.apply(this, args);
      const rows = name === "all" ? r.length : name === "get" && r !== undefined ? 1 : 0;
      write("sql", performance.now() - at, rows, this.sourceSQL);
      return r;
    };
  }
  const iterate = StatementSync.prototype.iterate;
  StatementSync.prototype.iterate = function* (...args) {
    const at = performance.now();
    let rows = 0;
    try {
      for (const row of iterate.apply(this, args)) {
        rows++;
        yield row;
      }
    } finally {
      write("sql", performance.now() - at, rows, this.sourceSQL);
    }
  };
  const exec = DatabaseSync.prototype.exec;
  DatabaseSync.prototype.exec = function (sql) {
    const at = performance.now();
    const r = exec.call(this, sql);
    write("sql", performance.now() - at, 0, sql);
    return r;
  };
}
