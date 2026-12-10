const L=require("fs").readFileSync(process.argv[2],"utf8").trim().split("\n").map(JSON.parse);
const U=["server","web","contract","api-client"], N=["test:unit","root:test:unit"];
const g=(s,ps,k)=>ps.reduce((a,p)=>a+(s[p]?.[k]||0),0);
for(const o of L){ const s=o.summary; console.log([o.pr,o.exportCommit,"d="+o.distance,"chg="+o.changedPaths,o.fullRun?"FULL":"", "unit "+g(s,U,"selected")+"/"+g(s,U,"total")+" "+(g(s,U,"selectedMs")/1000).toFixed(0)+"s/"+(g(s,U,"totalMs")/1000).toFixed(0)+"s", "e2e "+g(s,["e2e"],"selected")+"/"+g(s,["e2e"],"total"), "node "+g(s,N,"selected")+"/"+g(s,N,"total")+" "+(g(s,N,"selectedMs")/1000).toFixed(0)+"s", JSON.stringify(o.projectWide), JSON.stringify(o.reasons), o.timingsMs.select+"ms"].join(" | "))}
