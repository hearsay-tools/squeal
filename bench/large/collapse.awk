# `perf script -F comm,pid,time,ip,sym,dso`: one line per minute, thread and stack, only of the squeal binary.
/^[^ \t]/ || /^ *[^ \t].*[0-9]+\.[0-9]+: *$/ {
  t=$0; sub(/: *$/, "", t); n=split(t, a, /[ \t]+/); minute=int(a[n]/60); comm=a[1]; if(comm=="") comm=a[2]; stack=""; ours=0; next }
NF==0 { if (ours && stack!="") c[minute "\t" comm "\t" stack]++; stack=""; ours=0; next }
{ if ($0 ~ /\/squeal\)/) ours=1; f=$0; sub(/^ *[0-9a-f]+ /, "", f); sub(/ \([^()]*\)$/, "", f); gsub(/;/, ":", f); stack = f (stack=="" ? "" : ";" stack) }
END { for (k in c) print c[k] "\t" k }
