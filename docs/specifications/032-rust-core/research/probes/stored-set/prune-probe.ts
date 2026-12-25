// The clean-up of stable's own source, at a time given in days from now.
import { openStore } from "./core/store/open.js";
const [dir, days, cap] = process.argv.slice(2);
const store = openStore(dir as never) as any;
console.log(JSON.stringify(store.prune({ now: Date.now() + Number(days) * 86400000, retentionDays: 7, maxSizeMb: cap ? Number(cap) : null })));
store.close();
