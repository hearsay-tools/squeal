# Review 2 of 032-1227: what must stay true (written before the author's tests were read)
1. A list is taken only if a fresh walk in this worktree gives the same paths, packages and imports.
2. A name that led nowhere in the first tree is no evidence, whatever its text (`@/x`, `opt/x`, `app:x`, `util/x`), if an alias can take it.
3. An alias to a linked workspace package is an alias to project files.
4. `x.js` may be answered by any script ending; a new better match, a deletion or an edit refuses the list.
5. The head takes no list that the base refuses (it only adds a reason to refuse and a coarser stem).
6. An import by an alias that finds its file is no reason to refuse.
7. After a take-over, the settled answer and key are those of a worktree that shares nothing.
