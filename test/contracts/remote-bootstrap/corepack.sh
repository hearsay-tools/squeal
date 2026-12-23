# Corepack 0.34.0: unqualified enable also installs broken pnpm 12 shims.
set -eu
printf '%s\n' "$@" >> "$HOME/enabled"
[ "$1" = enable ] && [ "$2" = --install-directory ] || exit 1
if [ "$#" = 3 ] || [ "$4" = yarn ]; then
  ln -sfn /usr/bin/true "$3/yarn"
  ln -sfn /usr/bin/true "$3/yarnpkg"
fi
if [ "$#" = 3 ] || [ "$4" = pnpm ]; then
  ln -sfn /usr/bin/false "$3/pnpm"
  ln -sfn /usr/bin/false "$3/pnpx"
fi
