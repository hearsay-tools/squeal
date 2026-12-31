set +e
PART=$1; T=test/cli/install-sh-rust.test.ts
cargo build --locked -p squeal-cli 2>&1 | tail -1
cd ..; export SQUEAL_BIN=$PWD/rust/target/debug/squeal PROBE_OUT=$RUNNER_TEMP/steps.txt; : >$PROBE_OUT
[ $PART = before ] && git checkout -q HEAD^^ -- $T
[ $PART = after ] && { node_modules/.bin/biome check . 2>&1 | tail -3; pnpm run typecheck 2>&1 | tail -3; }
python3 - <<'P'
p='test/cli/install-sh-rust.test.ts';s=open(p).read()
log='writeFileSync(process.env.PROBE_OUT as string, `${expect.getState().currentTestName}\\t${at} %s\\n`, { flag: "a" });'
for a,w in (("          act();\n          return false;","done"),("          return true;\n        } finally","killed")):
    assert s.count(a)==1,a
    s=s.replace(a,a.replace("          return",log%w+"\n          return"))
open(p,'w').write(s)
P
[ $PART = local ] && unset CI
echo "CI=${CI-unset}"; s=$SECONDS
timeout 2400 pnpm exec vitest run --project isolated $T --reporter=default --reporter=json --outputFile.json=$RUNNER_TEMP/o.json >$RUNNER_TEMP/o.log 2>&1; e=$?
echo "RESULT $PART exit=$e $((SECONDS-s))s"; grep -E 'Killed at' $RUNNER_TEMP/o.log
node -e 'const r=JSON.parse(fs.readFileSync(process.argv[1])).testResults.flatMap(f=>f.assertionResults);const n={};for(const t of r)n[t.status]=(n[t.status]??0)+1;console.log("TESTS",r.length,JSON.stringify(n));let k=0,o=0;for(const t of r){if(/killed|after the kill/.test(t.title)){k+=t.duration;console.log("TIME",Math.round(t.duration/1000)+"s",t.fullName)}else o+=t.duration??0}console.log("SUM kill tests",Math.round(k/1000),"s, others",Math.round(o/1000),"s");for(const t of r)if(t.status==="failed")console.log("FAILED",t.fullName,t.failureMessages[0].slice(0,900))' $RUNNER_TEMP/o.json
echo "STEPS $(wc -l <$PROBE_OUT) lines, sha $(sha256sum <$PROBE_OUT | cut -c1-16)"
awk -F'\t' '{split($2,a," ");k[$1]=k[$1]" "a[1](a[2]=="done"?"e":"")}END{for(t in k)print "SEQ",t":"k[t]}' $PROBE_OUT | sort
[ $e = 0 ]
