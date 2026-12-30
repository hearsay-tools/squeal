#!/bin/bash
# One machine that worktree a, then worktree b, is copied to.
set -euo pipefail
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com
H=$RUNNER_TEMP/twice; mkdir "$H"; cd "$H"
printf '#!/bin/sh\nexec /usr/bin/git "$@"\n' > git
printf '#!/bin/bash\ncd "$HOME"; exec /bin/sh -c "${@: -1}"\n' > ssh; chmod +x git ssh
git init -q -b main a; (cd a; echo 0 > f; git add f; git commit -qm common; git worktree add -qb b ../b
 echo A > only-a; git add only-a; git commit -qm "commit A"; git tag -am x private)
(cd b; echo B > only-b; git add only-b; git commit -qm "commit B")
A=$(git -C a rev-parse HEAD); blob=$(git -C a rev-parse HEAD:only-a); echo "A=$A"
"$1" "$H" a; git -C a tag -d private; "$1" "$H" b
cd machine/root; set +e +o pipefail
for c in "rev-parse HEAD" "rev-parse HEAD@{1}" "reflog show --all" "log --reflog --format=%H_%s" "fsck --full" "fsck --full --no-reflogs" "cat-file -t $A" "cat-file -t $blob"; do echo "\$ git $c"; git $c 2>&1; done
