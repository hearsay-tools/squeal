//! The protected imports of one page or write. Never carry them between the two.
use super::{Main, Rule};
use rusqlite::{OptionalExtension, Result, Statement, Transaction, types::Value as Cell};

/// An import with its further identities, when nothing took a result from it
/// and it is not among the newest 5 (`src/core/store/prune-imports.ts`).
pub(in super::super) const IMPORTS: Rule = Rule {
    kind: Main,
    table: "imports",
    key: "id",
    due: "WITH p(id) AS (SELECT coalesce((SELECT import_id FROM import_identities WHERE id=?3),?3)),
        g(id) AS (SELECT id FROM p UNION SELECT i.id FROM p JOIN import_identities i ON i.import_id=p.id)
        SELECT EXISTS (SELECT 1 FROM p JOIN imports i ON i.id=p.id AND i.imported_at<?1)
        AND (SELECT id FROM p) NOT IN (SELECT value FROM json_each(?2) w)
        AND NOT EXISTS (SELECT 1 FROM p JOIN meta m ON m.key='importing:'||p.id
            WHERE CAST(m.value AS INTEGER)>=?1)
        AND NOT EXISTS (SELECT 1 FROM g JOIN results r ON r.worktree_id='import:'||g.id)
        AND NOT EXISTS (SELECT 1 FROM g JOIN known_states k ON k.origin_worktree='import:'||g.id
            WHERE k.origin_worktree GLOB 'import:*' AND k.worktree_id IN (SELECT id FROM worktrees))
        AND NOT EXISTS (SELECT 1 FROM g CROSS JOIN worktrees w JOIN import_rekeys r
            ON r.worktree_id=w.id AND r.import_id=g.id)",
    delete: &[
        "DELETE FROM import_files WHERE import_id=?3 AND (project,path) IN
            (SELECT project,path FROM import_files WHERE import_id=?3 LIMIT 256)",
        "DELETE FROM import_exported_files WHERE import_id=?3 AND (project,path) IN
            (SELECT project,path FROM import_exported_files WHERE import_id=?3 LIMIT 256)",
        UNLINK,
        "DELETE FROM meta WHERE key='importing:'||?3",
        "DELETE FROM imports WHERE id=?3",
    ],
};

pub(super) const UNLINK: &str = "DELETE FROM import_identities WHERE import_id=?3";

pub(super) fn newest(tx: &Transaction<'_>) -> Result<Cell> {
    tx.query_row(
        "SELECT json_group_array(id) FROM (SELECT id FROM imports
            WHERE id NOT IN (SELECT id FROM import_identities) ORDER BY imported_at DESC,id LIMIT 5)",
        [],
        |r| r.get(0),
    )
}

/// The write never deletes a protected import. But removing a parent's links
/// can make surviving identities eligible for the five before the next key.
/// Merge just those identities with the previous five, before UNLINK runs.
pub(super) const PROMOTE: &str = "SELECT (SELECT json_group_array(id) FROM (SELECT i.id FROM
            (SELECT value AS id FROM json_each(?1) UNION ALL
                SELECT id FROM import_identities WHERE import_id=?2) candidates
            CROSS JOIN imports i ON i.id=candidates.id
            WHERE i.id<>?2 ORDER BY i.imported_at DESC,i.id LIMIT 5))
        WHERE EXISTS (SELECT 1 FROM import_identities WHERE import_id=?2)";

pub(super) fn promote(merge: &mut Statement<'_>, newest: &mut Cell, parent: &Cell) -> Result<()> {
    if let Some(ids) = merge
        .query_row((&*newest, parent), |r| r.get(0))
        .optional()?
    {
        *newest = ids;
    }
    Ok(())
}
