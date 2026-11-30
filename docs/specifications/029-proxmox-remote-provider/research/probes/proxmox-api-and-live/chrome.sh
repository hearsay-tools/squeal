#!/bin/sh
# Throwaway (029 proxmox-api-and-live). After caps.sh downloaded Playwright's chromium headless
# shell: install its libraries with apt and load one page, without and with Chromium's sandbox.
H=$(ls $HOME/.cache/ms-playwright/chromium_headless_shell-*/*/chrome-headless-shell $HOME/.cache/ms-playwright/chromium_headless_shell-*/*/headless_shell 2>/dev/null | head -1)
echo "bin: ${H#$HOME/}"
S=""; [ "$(id -u)" = 0 ] || S=sudo
s=$(date +%s%N); $S env DEBIAN_FRONTEND=noninteractive apt-get install -y -q libnss3 libatk1.0-0t64 libatk-bridge2.0-0t64 libcups2t64 libxkbcommon0 libxcomposite1 libxdamage1 libxfixes3 libxrandr2 libgbm1 libpango-1.0-0 libcairo2 libasound2t64 libxshmfence1 > /tmp/chdeps.log 2>&1
echo "apt deps rc $? $(( ($(date +%s%N)-s)/1000000 )) ms; missing libs: $(ldd "$H" | grep -c 'not found')"
s=$(date +%s%N); r=$(timeout 30 "$H" --no-sandbox --dump-dom "data:text/html,<p>sq029-ok</p>" 2>&1 | grep -o sq029-ok | head -1); echo "no-sandbox $(( ($(date +%s%N)-s)/1000000 )) ms: ${r:-failed}"
s=$(date +%s%N); r=$(timeout 30 "$H" --dump-dom "data:text/html,<p>sq029-ok</p>" 2>&1 | grep -o "sq029-ok\|No usable sandbox[^.]*" | head -1); echo "with sandbox $(( ($(date +%s%N)-s)/1000000 )) ms: ${r:-failed}"
