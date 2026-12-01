import { DatabaseSync } from 'node:sqlite';
import { readFileSync } from 'node:fs';
const db = new DatabaseSync(process.env.SQUEAL_STORE, { readOnly: true });
const sql = readFileSync(process.argv[2], 'utf8');
const params = process.argv.slice(3);
const rows = db.prepare(sql).all(...params);
console.log(JSON.stringify(rows, null, 1));
