//! plausibility-viz: a small std-only server for the development view (ADR 11).
//!
//! It serves the static single-page app from a directory over HTTP and streams
//! a recorded run (JSON Lines from the simulator) to browsers over WebSocket as
//! JSON text frames, one envelope per event: `{"kind":...,"data":...}`.

pub mod base64;
pub mod http;
pub mod run;
pub mod sha1;
pub mod ws;
