# Q44 — what each form of the placed rows adds to the production build (2026-12-01)

**Question.** `scene-wasm-handoff` Q44: in what form do the placed rows reach the engine at construction?

**Method.** Copies of `packages/wasm-engine` at `f9e5dd0`, outside the repository. Each copy adds one
construction function, `engine_with_rows`. Build: `wasm-pack build --release --target bundler --
--no-default-features` (the `build:stable:core` command), rustc 1.94.1, wasm-pack 0.15.1. Brotli at
quality 11. The base build equals the repository's `dist-core` in size (167,876 bytes).

| Build | `.wasm` | `.wasm` brotli | glue `.js` | glue brotli | added brotli, both |
|---|---:|---:|---:|---:|---:|
| base | 167,876 | 53,241 | 19,759 | 5,557 | — |
| (a) track payload bytes | 170,694 | 54,063 | 20,512 | 5,695 | 960 |
| (b) typed arrays, string array | 171,036 | 54,239 | 24,357 | 6,442 | 1,883 |
| (c) JavaScript object | 172,572 | 54,695 | 23,836 | 6,444 | 2,341 |
| (d) a `Rows` object with methods | 170,699 | 53,982 | 23,322 | 6,235 | 1,419 |

**Limits.** The functions were built, not run. This is the stable gate build, not the nightly ship build.
The binding's own TypeScript (an encoder for (a), the packing for (b)) is not counted. The (a) probe
reads the bytes with its own loop. A build that reuses the track reader can be smaller.

**Two facts that matter more than size.**
- The track's placed payload is lossy. The pivot is stored in steps of 1/254 (`base/wire.rs` `qo`,
  `ORIGIN_SCALE`), and the colour in steps of 1/255 (`layers/text/wire.rs` `write_text_placed`). Both
  writers clamp to 0..1 first. A TypeScript twin that does the same turns a bad value into a legal one, and
  the engine's range checks never see it.
- With (c), the generated signature is `rows: any`. TypeScript checks no key.

**The probe code.** Each function ends in the same helper: decode the track, set the rows, call
`Engine::from_parts`.

```rust
/// (a) the rows as the track format's own placed payload, read by the existing byte reader.
#[wasm_bindgen]
pub fn engine_with_rows(track: &[u8], scenery: &[u8], text: &[u8]) -> Result<Engine, JsError> {
    use crate::base::wire::Reader;
    let bad = |e: crate::WireError| JsError::new(e.code());
    let (mut assets, mut placed, mut labels) = (Vec::new(), Vec::new(), Vec::new());
    let mut r = Reader { bytes: scenery, i: 0 };
    for _ in 0..r.uvarint().map_err(bad)? {
        let cell = r.u16().map_err(bad)?;
        assets.push(SceneryAsset { cell, cell_span: [r.uvarint().map_err(bad)?, r.uvarint().map_err(bad)?] });
    }
    for _ in 0..r.uvarint().map_err(bad)? {
        let asset = r.u16().map_err(bad)?;
        placed.push(PlacedObject { asset, rotation_origin: [r.qo().map_err(bad)?, r.qo().map_err(bad)?] });
    }
    r.finish().map_err(bad)?;
    let mut r = Reader { bytes: text, i: 0 };
    for _ in 0..r.uvarint().map_err(bad)? {
        let mut color = [0.0f32; 3];
        for c in &mut color { *c = f32::from(r.u8().map_err(bad)?) / 255.0; }
        labels.push(PlacedLabel { color, text: r.string().map_err(bad)? });
    }
    r.finish().map_err(bad)?;
    build(track, assets, placed, labels)
}

/// (b) typed arrays and a string array.
#[wasm_bindgen]
pub fn engine_with_rows(
    track: &[u8], asset_cells: &[u16], object_assets: &[u16], origins: &[f32],
    colors: &[f32], texts: Vec<String>,
) -> Result<Engine, JsError> {
    if asset_cells.len() % 3 != 0 || origins.len() != 2 * object_assets.len() || colors.len() != 3 * texts.len() {
        return Err(JsError::new("SCENE_TRACK"));
    }
    let assets = asset_cells.chunks_exact(3).map(|a| SceneryAsset { cell: a[0], cell_span: [u32::from(a[1]), u32::from(a[2])] }).collect();
    let placed = object_assets.iter().zip(origins.chunks_exact(2)).map(|(&asset, o)| PlacedObject { asset, rotation_origin: [o[0], o[1]] }).collect();
    let labels = texts.into_iter().zip(colors.chunks_exact(3)).map(|(text, c)| PlacedLabel { text, color: [c[0], c[1], c[2]] }).collect();
    build(track, assets, placed, labels)
}

/// (c) a JavaScript object, read with js-sys Reflect.
fn get(o: &JsValue, k: &str) -> Result<JsValue, JsError> {
    js_sys::Reflect::get(o, &JsValue::from_str(k)).map_err(|_| JsError::new("SCENE_TRACK"))
}
fn num(o: &JsValue, k: &str) -> Result<f64, JsError> { get(o, k)?.as_f64().ok_or_else(|| JsError::new("SCENE_TRACK")) }
fn string(o: &JsValue, k: &str) -> Result<String, JsError> { get(o, k)?.as_string().ok_or_else(|| JsError::new("SCENE_TRACK")) }
fn array(o: &JsValue, k: &str) -> Result<js_sys::Array, JsError> {
    let v = get(o, k)?;
    if js_sys::Array::is_array(&v) { Ok(js_sys::Array::from(&v)) } else { Err(JsError::new("SCENE_TRACK")) }
}
#[wasm_bindgen]
pub fn engine_with_rows(track: &[u8], rows: JsValue) -> Result<Engine, JsError> {
    let mut assets = Vec::new();
    for a in array(&rows, "assets")?.iter() {
        assets.push(SceneryAsset { cell: num(&a, "cell")? as u16, cell_span: [num(&a, "cols")? as u32, num(&a, "rows")? as u32] });
    }
    let mut placed = Vec::new();
    for o in array(&rows, "objects")?.iter() {
        placed.push(PlacedObject { asset: num(&o, "asset")? as u16, rotation_origin: [num(&o, "originX")? as f32, num(&o, "originY")? as f32] });
    }
    let mut labels = Vec::new();
    for l in array(&rows, "labels")?.iter() {
        labels.push(PlacedLabel { text: string(&l, "text")?, color: [num(&l, "r")? as f32, num(&l, "g")? as f32, num(&l, "b")? as f32] });
    }
    build(track, assets, placed, labels)
}

/// (d) a rows object with named methods, consumed by the constructor.
#[wasm_bindgen]
#[derive(Default)]
pub struct Rows { assets: Vec<SceneryAsset>, placed: Vec<PlacedObject>, labels: Vec<PlacedLabel> }
#[wasm_bindgen]
impl Rows {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Rows { Rows::default() }
    pub fn asset(&mut self, cell: u16, cols: u32, rows: u32) { self.assets.push(SceneryAsset { cell, cell_span: [cols, rows] }); }
    pub fn image(&mut self, asset: u16, origin_x: f32, origin_y: f32) { self.placed.push(PlacedObject { asset, rotation_origin: [origin_x, origin_y] }); }
    pub fn text(&mut self, text: String, r: f32, g: f32, b: f32) { self.labels.push(PlacedLabel { text, color: [r, g, b] }); }
}
#[wasm_bindgen]
pub fn engine_with_rows(track: &[u8], rows: Rows) -> Result<Engine, JsError> {
    build(track, rows.assets, rows.placed, rows.labels)
}

```
