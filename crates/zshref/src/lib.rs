//! `zshref` is a binary crate: the `zshref` CLI and, behind feature `mcp`,
//! the `zshref-mcp` server; usage in the READMEs.
//!
//! The library target is internal: it lets the binaries and tests share code.
//! Not a supported API; no semver guarantees. Its items are `doc(hidden)`.

#[doc(hidden)]
pub mod cli;
#[doc(hidden)]
pub mod lexicon;
#[doc(hidden)]
pub mod tools;

mod batch;
mod fuzzy;
mod index_version;
mod output;
mod resolver;

/// The project's home as `zshref --help` prints it, scheme-less. With
/// `mcp_readme_url!`, the one Rust site a repo, directory or README rename
/// touches. Macros, not `const`s: `concat!` takes literals only.
#[doc(hidden)]
#[macro_export]
macro_rules! project_url {
    () => {
        "github.com/carlwr/zsh-lexicon/tree/main/crates/zshref"
    };
}

/// `zshref-mcp --help`'s pointer to per-client setup.
#[doc(hidden)]
#[macro_export]
macro_rules! mcp_readme_url {
    () => {
        "github.com/carlwr/zsh-lexicon/blob/main/crates/zshref/README-MCP.md"
    };
}
