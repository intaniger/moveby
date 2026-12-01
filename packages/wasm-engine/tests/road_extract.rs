//! The one-time extraction of the two committed roads into `road.json` (road-file, decision 6). It reads
//! `home.bin` and `track.bin` and writes each road in the `gps` form into
//! `packages/moveby-build/tests/fixtures/road/`. The two files are committed. It writes only under
//! `ROAD_EXTRACT=1`:
//!
//! ```text
//!   ROAD_EXTRACT=1 cargo test --test road_extract
//! ```
//!
//! Nothing is lost on the way: the committed polylines are on the 1e-5° and decimetre grids, and every
//! lane and field bound is on the track file's centimetre grid.

#![cfg(not(target_arch = "wasm32"))] // it reads and writes files

use std::collections::BTreeSet;
use std::path::Path;

use wasm_engine::polyline::{decode, decode_elevation};
use wasm_engine::{
    DividerPattern, EngineConfig, FieldSpan, LaneSpan, RouteInput, Side, decode_config,
};

/// Each committed track and the name of its road file.
const ROADS: [(&str, &[u8]); 2] = [
    ("home", include_bytes!("fixtures/home.bin")),
    ("deployment-service", include_bytes!("fixtures/track.bin")),
];

fn point_lines(config: &EngineConfig) -> Vec<String> {
    let RouteInput::Polyline {
        encoded,
        elevation: Some(elevation),
    } = &config.route
    else {
        panic!("a committed track holds a polyline with an elevation");
    };
    let points = decode(encoded);
    let heights = decode_elevation(elevation);
    assert_eq!(points.len(), heights.len());
    // The shortest decimal of the grid's own number: `n / 1e5` and `d / 10`.
    let degrees = |value: f64| (value * 1e5).round() / 1e5;
    points
        .iter()
        .zip(heights)
        .map(|(&(lat, lng), height)| {
            format!(
                r#"{{ "lat": {}, "lng": {}, "height": {} }}"#,
                degrees(lat),
                degrees(lng),
                (f64::from(height) * 10.0).round() / 10.0
            )
        })
        .collect()
}

/// One entry per span, and a closing entry (the defaults) where the road returns to the default: after a
/// span that no other span follows at once. No committed span reaches its route's end.
fn lane_lines(spans: &[LaneSpan]) -> Vec<String> {
    let mut lines = Vec::new();
    for (index, span) in spans.iter().enumerate() {
        let divider = match span.divider_pattern {
            DividerPattern::Dashed => "dashed",
            DividerPattern::Solid => "solid",
            DividerPattern::Double => "double",
        };
        let [red, green, blue] = span
            .divider_color
            .map(|component| (component * 255.0).round() as u8);
        lines.push(format!(
            r##"{{ "from": {}, "count": {}, "divider": "{divider}", "color": "#{red:02x}{green:02x}{blue:02x}", "dash": [{}, {}] }}"##,
            span.start, span.lane_count, span.dash_on, span.dash_gap
        ));
        if spans.get(index + 1).is_none_or(|next| next.start != span.end) {
            lines.push(format!(r#"{{ "from": {} }}"#, span.end));
        }
    }
    lines
}

/// The `along` entries: one at each place where a side changes. A side that starts a span there names
/// its tile. A side whose span ends there, with no span after it, names `null`.
fn along_lines(spans: &[FieldSpan]) -> Vec<String> {
    let covers = |span: &FieldSpan, side: Side| span.side == side || span.side == Side::Both;
    // Bounds are metres on the centimetre grid: compare them as whole centimetres.
    let cm = |metres: f32| (metres * 100.0).round() as i64;
    let places: BTreeSet<i64> = spans
        .iter()
        .flat_map(|span| [Some(span.start), span.end])
        .flatten()
        .map(cm)
        .collect();
    let mut lines = Vec::new();
    for place in places {
        let mut keys = vec![format!(r#""from": {}"#, place as f64 / 100.0)];
        for (side, name) in [(Side::Left, "left"), (Side::Right, "right")] {
            let of_side = || spans.iter().filter(|span| covers(span, side));
            if let Some(span) = of_side().find(|span| cm(span.start) == place) {
                let cell = span.sprite.expect("a committed field is an atlas cell");
                assert_eq!(span.cell_span, [1, 1], "a road file's tile is one cell");
                keys.push(format!(r#""{name}": "tile{cell}""#));
            } else if of_side().any(|span| span.end.map(cm) == Some(place)) {
                keys.push(format!(r#""{name}": null"#));
            }
        }
        lines.push(format!("{{ {} }}", keys.join(", ")));
    }
    lines
}

fn road_json(config: &EngineConfig) -> String {
    let list = |lines: Vec<String>, indent: &str| {
        let separator = format!(",\n{indent}");
        format!("{indent}{}", lines.join(&separator))
    };
    let tiles: BTreeSet<u16> = config.fields.iter().filter_map(|span| span.sprite).collect();
    let tiles: Vec<String> = tiles
        .iter()
        .map(|cell| format!(r#""tile{cell}": {cell}"#))
        .collect();
    format!(
        "{{\n  \"$schema\": \"../../../road.schema.json\",\n  \"version\": 1,\n  \"route\": {{\n    \"gps\": [\n{}\n    ]\n  }},\n  \"lanes\": [\n{}\n  ],\n  \"fields\": {{\n    \"tiles\": {{ {} }},\n    \"along\": [\n{}\n    ]\n  }}\n}}\n",
        list(point_lines(config), "      "),
        list(lane_lines(&config.lane_spans), "    "),
        tiles.join(", "),
        list(along_lines(&config.fields), "      "),
    )
}

#[test]
fn write_extracted_roads() {
    if std::env::var("ROAD_EXTRACT").as_deref() != Ok("1") {
        return;
    }
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../moveby-build/tests/fixtures/road");
    for (name, bin) in ROADS {
        let config = decode_config(bin).expect("the committed track decodes");
        let grid = config.fields_atlas.expect("a committed track has fields");
        let path = directory.join(format!("{name}.road.json"));
        std::fs::write(&path, road_json(&config)).expect("write the road file");
        eprintln!(
            "WROTE {} (grid {} x {}, {} x {} px)",
            path.display(),
            grid.cols,
            grid.rows,
            grid.px_width,
            grid.px_height
        );
    }
}
