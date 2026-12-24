pub mod data;
pub mod json;
pub mod mcp;
pub mod nl;
pub mod query;

pub use data::{
    canonical_team, normalize_text, parse_date, resolve_data_dir, teams_match, Match, Player,
    Store, TEAM_ALIASES,
};
pub use mcp::{call_tool, handle_request};
pub use nl::answer_query;
pub use query::*;
