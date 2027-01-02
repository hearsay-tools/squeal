// 30 worktrees, 50 folders, and only this: all 30 sessions are in a turn that goes on for five minutes. (032-1429)
import { scene } from "./rest-30-1000.mjs";

export default scene(30, 50, { onlyTurn: true, halves: 10 });
