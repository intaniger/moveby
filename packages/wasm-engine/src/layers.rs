//! LAYERS — one folder per owner (OQ1 c): the layer struct + its whole `impl` in `name.rs`,
//! its other pieces (schema / wire / mesh / layout) in `name/` (ST2). A layer never names
//! another layer (page 6, seam 1).

pub(crate) mod field;
pub(crate) mod light;
pub(crate) mod road;
pub(crate) mod scenery;
pub(crate) mod text;
