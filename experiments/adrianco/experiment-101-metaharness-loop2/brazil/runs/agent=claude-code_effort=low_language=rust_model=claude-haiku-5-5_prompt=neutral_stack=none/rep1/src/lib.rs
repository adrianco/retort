//! Brazilian soccer knowledge server: data loading, query engine and MCP interface.

pub mod data_dir;
pub mod date;
pub mod db;
pub mod load;
pub mod mcp;
pub mod model;
pub mod query_matches;
pub mod query_players;
pub mod render;
pub mod team;
pub mod tools;

pub use db::Database;
pub use team::{TeamName, fold, parse_team};
