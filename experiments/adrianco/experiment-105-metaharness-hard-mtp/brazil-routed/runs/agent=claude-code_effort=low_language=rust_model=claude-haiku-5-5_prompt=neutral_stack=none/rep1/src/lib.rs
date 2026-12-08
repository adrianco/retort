//! Brazilian soccer MCP server library.
//!
//! Layers:
//! - `json`, `csv`, `date`, `team`: std-only parsing and normalisation primitives
//! - `data`: loads the six Kaggle CSV files into a unified `Dataset`
//! - `query`: pure filtering and aggregation (records, standings, head-to-head, players)
//! - `tools`: MCP tool catalogue, argument validation, text formatting
//! - `rpc`: JSON-RPC 2.0 / MCP message handling over stdio

pub mod csv;
pub mod data;
pub mod date;
pub mod json;
pub mod query;
pub mod rpc;
pub mod team;
pub mod tools;

pub use data::Dataset;
pub use rpc::handle_line;
