"""mut.py <name> <recorder> <observe-runtime>"""
import sys
n,rec,jest=sys.argv[1:]
M=dict(lower=(rec,"time > start && ",""),second=(rec," && time % 1000 !== 0",""),mark=(rec,"globalThis[STARTED] ?? since","since"),
 two=(rec,"Number.POSITIVE_INFINITY","Math.max(since, last.at)"),former=(rec,"Math.max(since, last.at)","since"),reset=(rec,"    last = { file: undefined, at: now() };\n    since = last.at;\n",""),
 told=(jest,"      globalThis[STARTED] = Date.now();\n",""),proof=(rec,"if (lstatSync(up, { throwIfNoEntry: false })) break;",""))
f,a,b=M[n]; s=open(f).read(); assert s.count(a)==1,(n,s.count(a)); open(f,"w").write(s.replace(a,b))
