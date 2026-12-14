//! Barrel-module detection for `squeal impact` (spec 015 D11).
use oxc_allocator::Allocator;
use oxc_ast::ast::{ImportDeclarationSpecifier, Statement};
use oxc_parser::Parser;
use oxc_span::SourceType;

/// A facade has only imports and exports, and at least one value dependency.
pub fn is_barrel(source: &str, path: &str) -> bool {
    let Some((_, ext @ ("js" | "ts" | "jsx" | "tsx" | "cjs" | "cts" | "mjs" | "mts"))) =
        path.rsplit_once('.')
    else {
        return false;
    };
    let Ok(kind) = SourceType::from_extension(ext) else {
        return false;
    };
    let arena = Allocator::default();
    let parsed = Parser::new(&arena, source, kind.with_module(true)).parse();
    if !parsed.diagnostics.is_empty() || !parsed.program.directives.is_empty() {
        return false;
    }
    let mut value = false;
    for statement in &parsed.program.body {
        value |= match statement {
            Statement::ImportDeclaration(import) => {
                import.import_kind.is_value()
                    && import.specifiers.as_ref().is_none_or(|specs| {
                        specs.is_empty()
                            || specs.iter().any(|s| match s {
                                ImportDeclarationSpecifier::ImportSpecifier(i) => {
                                    i.import_kind.is_value()
                                }
                                _ => true,
                            })
                    })
            }
            Statement::ExportAllDeclaration(export) => export.export_kind.is_value(),
            Statement::ExportFromDeclaration(export) => {
                export.export_kind.is_value()
                    && (export.specifiers.is_empty()
                        || export.specifiers.iter().any(|s| s.export_kind.is_value()))
            }
            Statement::EmptyStatement(_) | Statement::ExportNamedDeclaration(_) => false,
            _ => return false,
        };
    }
    value
}
