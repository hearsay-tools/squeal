#!/usr/bin/env bash
# Throwaway (031 boat-api-and-live). One acquire the way a provider would do it over the API:
# create with an Idempotency-Key (and a retry with the same key), authorize a key as soon as
# the API takes it, then plain ssh until it answers. Prints seconds since the create call.
# Usage: acquire.sh <type> <name> <keydir>
set -u
TYPE=$1; NAME=$2; K=$3
KEY=sq031-$(date +%s)-$RANDOM
BODY="{\"type\":\"$TYPE\",\"noEnv\":true,\"ttlSeconds\":1800,\"name\":\"$NAME\",\"labels\":{\"squeal-research\":\"031-01\"}}"
t0=$(date +%s.%N); el() { echo "$(date +%s.%N) - $t0" | bc; }
R=$(node api.mjs POST /sandboxes "$BODY" --idem "$KEY"); echo "$R" > /tmp/sq031-create.json
ID=$(echo "$R" | node -pe 'JSON.parse(require("fs").readFileSync(0,"utf8")).body.sandbox.id')
echo "$(el) s create 202 id=$ID state=$(echo "$R" | node -pe 'JSON.parse(require("fs").readFileSync(0,"utf8")).body.sandbox.state')"
R2=$(node api.mjs POST /sandboxes "$BODY" --idem "$KEY")
echo "$(el) s retry same key: $(echo "$R2" | node -pe 'const j=JSON.parse(require("fs").readFileSync(0,"utf8"));j.status+" "+(j.body.code||j.body.type)+" id="+(j.body.sandbox&&j.body.sandbox.id)+" "+(j.headers.ratelimit||"")')"
R3=$(node api.mjs POST /sandboxes "${BODY/1800/1801}" --idem "$KEY")
echo "$(el) s same key other body: $(echo "$R3" | node -pe 'const j=JSON.parse(require("fs").readFileSync(0,"utf8"));j.status+" "+(j.body.code||j.body.type)')"
until out=$(node sshkey.mjs "$ID" "$K/id.pub" "$K/id" "$K"); do echo "$(el) s sshkey: $(echo "$out" | node -pe 'const j=JSON.parse(require("fs").readFileSync(0,"utf8"));j.status+" "+j.code')"; sleep 1; done
echo "$(el) s sshkey ok (state now $(node api.mjs GET /sandboxes/$ID | node -pe 'JSON.parse(require("fs").readFileSync(0,"utf8")).body.sandbox.state'))"
mapfile -t A < "$K/$ID.args"
until ssh -T -o BatchMode=yes -o ConnectTimeout=5 -o ControlMaster=auto -o ControlPath=/tmp/sq031-cm-$ID -o ControlPersist=900 -o ServerAliveInterval=15 -o ServerAliveCountMax=3 "${A[@]}" true 2>/tmp/sq031-ssh-err; do echo "$(el) s ssh not yet: $(head -c 120 /tmp/sq031-ssh-err)"; sleep 1; done
echo "$(el) s first ssh ok"
echo "$ID" > "$K/last-id"
