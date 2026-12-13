//! Core plan model and primitives for the Rhei agent runtime.
//!
//! This crate owns the shared pieces that runtime drivers build on:
//! - token definitions and a tokenizer in [`crate::tokens`] and [`crate::lexer`]
//! - AST types in [`crate::ast`]
//! - the markdown plan parser in [`parse`]
//! - callback context and workspace helpers used by execution commands
//!
//! Most consumers only need [`parse`] plus the public AST types
//! from [`crate::ast`].

pub mod ast;
/// The one serialized account beneath every neural start.
/// §AR-neural-admission
pub mod budget;
pub mod callback;
/// The directories no upward walk of rhei's looks in, nor above them.
/// §FS-rhei-panta.6.8
pub mod ceiling;
/// The language's one reading of a fenced code block.
/// §FS-rhei-plan-language.2.1
pub mod fence;
/// What a gating state shows and asks a person. §FS-rhei-gate-brief
pub mod gate;
/// The language's one reading of a document's header.
/// §FS-rhei-plan-language.2.3
pub mod header;
pub mod lexer;
/// The keys rhei writes into a task's metadata, and the one conversion every
/// JSON surface that publishes frontmatter uses.
/// §FS-rhei-transitions.2.5 §FS-rhei-render.3.1.1
pub mod metadata;
/// One rendering of an amount of money, and one reading of one.
/// §FS-rhei-cost-accounting.5
pub mod money;
/// The language's shared node-heading recognition. §FS-rhei-plan-language.2.4
pub mod node_heading;
/// Waiting out an access another process's open handle refuses.
/// §AR-agent-orchestrator-workflow.3.3.1.1
pub mod open_handle;
pub mod parser;
pub mod platform;
/// The project's record of removed, never-reissued ticket ids.
/// §FS-rhei-remove.5
pub mod retired;
pub mod source;
pub mod state_machine;
/// The MCP servers and skills one task names for its own agent invocations.
/// §FS-rhei-task-tooling
pub mod task_tooling;
#[cfg(test)]
pub(crate) mod test_support;
pub(crate) mod text;
pub mod tokens;
pub mod workspace;

pub use lexer::{tokenize, Tokenizer};
pub use parser::parse;
pub use tokens::Token;

/// Returns the crate version reported by Cargo metadata.
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Returns a short human-readable help string for compatibility surfaces.
///
/// The main command-line experience lives in the [`rhei-cli`](../../rhei-cli/src/main.rs)
/// binary crate.
pub fn help_text() -> String {
    "Rhei - agent runtime for governed Markdown workflows\n\nUsage:\n  rhei [OPTIONS]\n\nFor now, use --help and --version."
        .to_string()
}
pub mod root_access;
pub mod transition_history;
