//! ROUTE — the route's own pieces: the polyline importer, the sample-table integration and
//! its lane rules (OQ3: Route). Runs before `Core` exists; everything above reads it.

pub mod polyline; // `pub`: re-exported as `wasm_engine::polyline`
pub mod track; // re-exported as `wasm_engine::track`
pub(crate) mod sample;
pub(crate) mod schema;
pub(crate) mod wire;
