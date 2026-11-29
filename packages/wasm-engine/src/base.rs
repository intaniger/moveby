//! BASE — the leaves every higher level may use, and which import only `base/` (the import
//! rule). Math primitives (`vec`), the byte-varint codecs (`varint`), the expression engine
//! (`expr`), the engine-wide constants (`consts`) — one folder per owner group (OQ1 c).

pub mod vec; // `pub`: the crate root re-exports the module (`wasm_engine::vec` — the tests/ path)
pub(crate) mod varint;
pub mod expr; // re-exported as `wasm_engine::expr`
pub mod consts; // re-exported as `wasm_engine::consts`
pub mod atlas; // root re-export: `AtlasGrid`
pub(crate) mod color;
pub(crate) mod wire;
