set -eu
node -v; pnpm -v
grep -im1 bogomips /proc/cpuinfo
dd if=/dev/zero of=flush bs=4K count=1 oflag=dsync
node bench/gen-project.mjs template 500
cd template
pnpm install --silent
git init -q -b main
git add -A
git -c user.name=bench -c user.email=bench@example.invalid commit -qm 'bench project'
