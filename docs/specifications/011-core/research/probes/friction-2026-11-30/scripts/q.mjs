import { DatabaseSync } from 'node:sqlite';
const db = new DatabaseSync(process.env.DB);
const sql = process.argv[2]; const args = process.argv.slice(3);
const rows = db.prepare(sql).all(...args);
console.log(JSON.stringify(rows, null, 0).replaceAll('},{','},\n{'));
