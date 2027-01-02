#!/bin/bash
# A package with Vitest and a local package in three versions. Fills the pnpm store.
set -euo pipefail
v=$1; case $v in 3) n=3.2.4;; 4) n=4.1.10;; 5) n=5.0.3;; esac
d=$TEMPLATE/$v; mkdir -p $d/vendor; export npm_config_store_dir=$PNPM_STORE
for k in 1 2 3; do
  w=$TEMPLATE/rates-$v-$k/package; mkdir -p $w
  val=1; [ $k = 2 ] && val=2
  echo "{\"name\":\"rates\",\"version\":\"$k.0.0\",\"type\":\"module\",\"main\":\"./index.js\"}" > $w/package.json
  if [ $k = 1 ]; then echo "export const rate=1;" > $w/index.js; else echo "export {rate} from './inner.js';" > $w/index.js; echo "export const rate=$val;" > $w/inner.js; fi
  tar -C $TEMPLATE/rates-$v-$k -czf $d/vendor/rates-$k.0.0.tgz package
done
cd $d; echo '{"name":"p","private":true,"type":"module"}' > package.json
pnpm add -D vitest@$n >/dev/null
for k in 3 2 1; do pnpm add -D ./vendor/rates-$k.0.0.tgz >/dev/null; done
cat package.json; ls
