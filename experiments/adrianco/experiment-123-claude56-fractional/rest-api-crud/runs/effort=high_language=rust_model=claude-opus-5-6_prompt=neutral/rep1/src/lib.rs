//! REST API for managing a book collection, backed by SQLite.

mod api;
mod error;
mod model;
mod store;

pub use api::router;
pub use model::{Book, BookInput, NewBook};
pub use store::Store;
