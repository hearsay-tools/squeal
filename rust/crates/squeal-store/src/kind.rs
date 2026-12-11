//! The three stores and their tables (`test/contracts/store/README.md`).

/// One of the SQLite files under `<common-dir>/squeal/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreKind {
    /// `store.sqlite`: worktrees, revisions, checks, results, states, transitions.
    Main,
    /// `code.sqlite`: complexity counts and coverage.
    Code,
    /// `lint.sqlite`: lint checks and findings.
    Lint,
}

impl StoreKind {
    pub const ALL: [StoreKind; 3] = [StoreKind::Main, StoreKind::Code, StoreKind::Lint];

    /// The file's name, as `rows.jsonl`'s `db` and `schema.sql`'s sections name it.
    pub fn file_name(self) -> &'static str {
        match self {
            StoreKind::Main => "store.sqlite",
            StoreKind::Code => "code.sqlite",
            StoreKind::Lint => "lint.sqlite",
        }
    }

    /// The tables of `user_version` 1, made when the store is created.
    pub fn versioned_tables(self) -> &'static [&'static str] {
        match self {
            StoreKind::Main => &[
                "meta",
                "worktrees",
                "revisions",
                "file_hashes",
                "test_files",
                "test_file_keys",
                "checks",
                "failure_texts",
                "results",
                "checkpoints",
                "runs",
                "known_states",
                "transitions",
                "consumers",
                "consumer_views",
            ],
            StoreKind::Code => &[
                "meta",
                "counts",
                "files",
                "checks",
                "states",
                "transitions",
                "views",
                "coverage",
            ],
            StoreKind::Lint => &[
                "meta",
                "checks",
                "results",
                "states",
                "transitions",
                "views",
            ],
        }
    }

    /// The additive tables, made on first write or at daemon start with no version raise: a
    /// store may lack any of them, and a reader reads a missing one as empty (spec 032 D8).
    pub fn lazy_tables(self) -> &'static [&'static str] {
        match self {
            StoreKind::Main => &[
                "environments",
                "worktree_environment_hashes",
                "test_file_imports",
                "environment_walks",
                "test_file_closure_paths",
                "test_file_list_walks",
                "test_file_own_walks",
                "test_file_list_package_views",
                "request_covered_files",
                "imports",
                "import_files",
                "import_exported_files",
                "import_identities",
                "import_rekeys",
                "state_born",
                // Row 025-58 (`src/core/store/listing-views.ts`), made by the first write.
                "worktree_listing_views",
            ],
            StoreKind::Code => &["coverage_parts"],
            StoreKind::Lint => &[],
        }
    }

    /// True for a table this store may lack ([`StoreKind::lazy_tables`]).
    pub fn is_lazy(self, table: &str) -> bool {
        self.lazy_tables().contains(&table)
    }
}
