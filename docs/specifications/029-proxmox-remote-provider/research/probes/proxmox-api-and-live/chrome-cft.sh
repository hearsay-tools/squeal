#!/bin/sh
# Throwaway (029 proxmox-api-and-live). Playwright's installer hung after its download on both
# guests; fetch Chrome for Testing's headless shell directly, then load one page with and without
# Chromium's sandbox.
cd /tmp && rm -rf cft && mkdir cft && cd cft
U=$(curl -fsSL https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json | python3 -c 'import json,sys; d=json.load(sys.stdin)["channels"]["Stable"]; print([x["url"] for x in d["downloads"]["chrome-headless-shell"] if x["platform"]=="linux64"][0])')
s=$(date +%s%N); curl -fsSL -o h.zip "$U" && python3 -m zipfile -e h.zip . ; echo "download+unzip rc $? $(( ($(date +%s%N)-s)/1000000 )) ms: ${U##*/chrome-for-testing-public/}"
H=$(ls /tmp/cft/*/chrome-headless-shell | head -1); chmod +x "$H"
echo "missing libs: $(ldd "$H" | grep -c 'not found')"
s=$(date +%s%N); r=$(timeout 30 "$H" --no-sandbox --dump-dom "data:text/html,<p>sq029-ok</p>" 2>&1 | grep -o sq029-ok | head -1); echo "no-sandbox $(( ($(date +%s%N)-s)/1000000 )) ms: ${r:-failed}"
s=$(date +%s%N); out=$(timeout 30 "$H" --dump-dom "data:text/html,<p>sq029-ok</p>" 2>&1); r=$(echo "$out" | grep -o "sq029-ok" | head -1); echo "with sandbox $(( ($(date +%s%N)-s)/1000000 )) ms: ${r:-failed: $(echo "$out" | grep -i -m1 -o '[^]]*sandbox[^.]*' | cut -c1-160)}"
