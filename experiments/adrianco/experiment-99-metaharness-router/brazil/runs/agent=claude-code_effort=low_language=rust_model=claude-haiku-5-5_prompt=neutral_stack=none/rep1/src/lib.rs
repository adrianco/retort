//! Brazilian soccer knowledge base and MCP server.
//!
//! Context: loads the six Kaggle CSV datasets in `data/kaggle/` into memory,
//! normalises team names and dates, and answers match, team, competition and
//! player queries. `mcp` exposes those queries as MCP tools over stdio JSON-RPC.
//!
//! Modules:
//! - `dates`: multi-format date parsing (ISO, ISO with time, DD/MM/YYYY).
//! - `teams`: team name normalisation (state suffixes, accents, aliases).
//! - `data`: CSV loading, de-duplication and the in-memory `Dataset`.
//! - `query`: match search, team records, head-to-head, standings, stats, players.
//! - `tools`: MCP tool definitions, argument validation and text formatting.
//! - `mcp`: JSON-RPC 2.0 request handling and the stdio serve loop.

use std::fmt;

pub mod data;
pub mod dates;
pub mod mcp;
pub mod query;
pub mod teams;
pub mod tools;

/// Error for invalid input or an unanswerable query. Its message is shown to the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryError(pub String);

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for QueryError {}
