set +e
unset CARGO_PROFILE_DEV_DEBUG
cargo build --locked -p squeal-cli 2>&1 | tail -1; ls -l target/debug/squeal | awk '{print "native bytes",$5}'
cd ..; export SQUEAL_BIN=$PWD/rust/target/debug/squeal
cat > test/cli/probe-io.ts <<'T'
// Bytes per test: this process with its ended children, and by which call in this process.
import fs from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { afterEach, beforeEach, expect } from "vitest";
const io = () => Object.fromEntries(fs.readFileSync("/proc/self/io","utf8").trim().split("\n").map(l=>{const [k,v]=l.split(": ");return [k,Number(v)];})) as Record<string,number>;
let own: Record<string,number> = {};
const size=(p:any)=>{try{const s=fs.lstatSync(p);if(s.isFile())return s.size;if(s.isDirectory())return (fs.readdirSync(p) as string[]).reduce((n,x):number=>n+size(p+"/"+x),0);}catch{}return 0;};
for (const name of ["copyFileSync","cpSync","writeFileSync"] as const){const real=(fs as any)[name];(fs as any)[name]=(...a:any[])=>{const n=name==="writeFileSync"?Buffer.byteLength(a[1]):size(a[0]);own[name]=(own[name]??0)+n;return real(...a);};}
syncBuiltinESMExports();
let was=io(),at=0;
beforeEach(()=>{own={};was=io();at=performance.now();});
afterEach(()=>{const n=io();const mb=(x:number)=>Math.round(x/1e5)/10;fs.appendFileSync(process.env.PROBE_OUT!,`COST ${mb(n.wchar-was.wchar)} ${mb(n.write_bytes-was.write_bytes)} ${mb(n.cancelled_write_bytes-was.cancelled_write_bytes)} ${Math.round(performance.now()-at)}ms ${JSON.stringify(Object.fromEntries(Object.entries(own).map(([k,v])=>[k,mb(v)])))} ${expect.getState().testPath!.split("/").pop()} ${expect.getState().currentTestName}\n`);});
T
F="install-sh-rust install-sh-removed-worktree update-cutover install-sh-claude-cached install-sh-ending rust-release-scripts"
for f in $F; do sed -i '1i import "./probe-io.js";' test/cli/$f.test.ts; done
export PROBE_OUT=$RUNNER_TEMP/cost.txt; : >$PROBE_OUT
one() { s=$SECONDS; timeout 1500 pnpm exec vitest run --project isolated test/cli/$1.test.ts >$RUNNER_TEMP/$1.log 2>&1; echo "FILE $1 exit=$? $((SECONDS-s))s $(grep -E '^ +Tests ' $RUNNER_TEMP/$1.log)"; grep -E '^ (FAIL|×)' $RUNNER_TEMP/$1.log | sort -u | cut -c1-220 | head -12; }
one install-sh-rust & ( for f in ${F#* }; do one $f; done ) & wait
awk '{w[$7]+=$2;d[$7]+=$3;c[$7]+=$4;t[$7]+=$5;n[$7]++}END{for(f in w)printf "SUM %s tests %d, %d MB written, %d MB for the disk, %d MB of them cancelled, %d s\n",f,n[f],w[f],d[f],c[f],t[f]/1000}' $PROBE_OUT
sort -k2 -rn $PROBE_OUT | head -${TOP:-60} | cut -c1-260
