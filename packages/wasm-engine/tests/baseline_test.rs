//! The baseline gate (RFC `lib-baseline-gate`): every frame of the two real tracks, digested bit for bit.
//!
//! The moveby extraction reshapes the engine in place. A step that promises "no pixel changes" proves it
//! here. The test replays one fixed script of the calls the apps make. After each frame it reads what the
//! render passes read, and compares one digest per part with a committed golden file. There is no
//! tolerance: one changed bit fails.
//!
//! The script, for each track at 16:9 and at 9:16, on a fresh engine:
//!
//! ```text
//!   Forward   s = 0, 5, 10, …, track_length
//!   3 dwells  one Rewind frame at s = 0, then one position held while time runs
//!   Back      s = track_length, track_length − 50, …, 0
//! ```
//!
//! The fixtures hold no animation (`lib-retire-animation` Phase 1), so a held position must draw one
//! picture for as long as it is held.
//!
//! Rewrite the goldens ("bless"): `BASELINE_BLESS=1 cargo test --test baseline_test`.
//!
//! **Who may bless.** Only an RFC that changes the output by design, in its own commit.
//! `lib-retire-animation` does, twice: its Phase 1 (the fixtures lose their animation) and its Phase 4
//! (the clock goes). lib-core-and-layers, lib-tagged-track, lib-layer-composer, lib-world-objects,
//! lib-route-camera, road-file, scene-wasm-handoff and lib-package each say "no bless". So a red gate is
//! a defect until an RFC says otherwise.
//!
//! **What a later RFC may change here.** Only how this file reaches the engine: a field path
//! (`lib-core-and-layers` moves the fields two tests read), or a call that an RFC removes
//! (`lib-route-camera` removed `set_paused` and `set_velocity`, 2026-11-29 — the script drives
//! position with `seek` alone). The positions the script visits, the
//! values a frame records, `digest`, the guards and the golden files stay.
//!
//! On a failure, `BASELINE_DUMP=1` writes that frame's values to `target/baseline-dump/`.
//!
//! The digests are exact `f32` bits. `sin`, `cos` and `exp` come from the platform's math library, so
//! another platform or toolchain can differ with no engine change. Each golden file names where it was
//! recorded, and a failure prints that line beside the current one.

#![cfg(not(target_arch = "wasm32"))] // it reads and writes files

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use wasm_engine::{
    Driver, Engine, EngineConfig, EngineTestExt, SceneryObject, decode_config, encode_config,
};

/// One track the gate rides. `bin` is interactive-resume's file at `663e262`, migrated to format 5: other
/// bytes, an equal decoded config (lib-tagged-track). The original `home.bin` is in `fixtures/v4/`.
struct Ride {
    name: &'static str,
    bin: &'static [u8],
    /// Does the track draw text? Stated here, not read from the decoded config, so a decoder that drops
    /// the labels cannot also drop the check.
    has_text: bool,
    /// Does the track have time-driven animations? Stated for the same reason.
    has_time_animations: bool,
    /// The positions (m) of the three dwells.
    dwells: [f32; 3],
}

/// The dwells keep objects 3 and 4 (s = 14.99 and 15) ahead of the camera.
const HOME: Ride = Ride {
    name: "home",
    bin: include_bytes!("fixtures/home.bin"),
    has_text: false,
    has_time_animations: false,
    dwells: [0.0, 5.0, 10.0],
};

/// The dwells are short of objects 8 and 10 (s = 169.5 and 170), 45 and 46 (s = 791) and 188 and 192
/// (s = 2270 and 2280).
const TRACK: Ride = Ride {
    name: "track",
    bin: include_bytes!("fixtures/track.bin"),
    has_text: true,
    has_time_animations: false,
    dwells: [156.0, 777.0, 2244.0],
};

const ASPECTS: [f32; 2] = [16.0 / 9.0, 9.0 / 16.0]; // a landscape desktop, a portrait phone
const DT: f32 = 1.0 / 60.0; // every frame, as at 60 fps
const FORWARD_STEP_M: f32 = 5.0;
const BACK_STEP_M: f32 = 50.0;
const REWIND_TO_M: f32 = 0.0; // before every arm point of both tracks
const MIN_DWELL_FRAMES: usize = 180; // 3 s
const SETTLE_FRAMES: usize = 60; // held after the slowest armed animation has had its duration

// ── The script ───────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
enum Segment {
    Forward,
    Rewind,
    Dwell(usize),
    Back,
}

/// The seek position of every frame, in order: a function of the track's content alone.
fn script(config: &EngineConfig, length: f32, dwells: [f32; 3]) -> Vec<(Segment, f32)> {
    script_with(length, dwells, dwells.map(|at| dwell_frames(config, at)))
}

/// `script` with the three dwell lengths (frames) given.
fn script_with(length: f32, dwells: [f32; 3], held_for: [usize; 3]) -> Vec<(Segment, f32)> {
    let forward = (0u16..)
        .map(|i| f32::from(i) * FORWARD_STEP_M)
        .take_while(|&s| s < length)
        .chain([length]);
    let mut steps: Vec<_> = forward.map(|s| (Segment::Forward, s)).collect();
    for (i, &at) in dwells.iter().enumerate() {
        steps.push((Segment::Rewind, REWIND_TO_M));
        let held = (Segment::Dwell(i), at);
        steps.extend(std::iter::repeat_n(held, held_for[i]));
    }
    let back = (0u16..)
        .map(|i| length - f32::from(i) * BACK_STEP_M)
        .take_while(|&s| s > 0.0)
        .chain([0.0]);
    steps.extend(back.map(|s| (Segment::Back, s)));
    steps
}

/// How long a dwell at `position` holds: until the slowest time-driven animation armed there has had its
/// duration, and never less than `MIN_DWELL_FRAMES`.
fn dwell_frames(config: &EngineConfig, position: f32) -> usize {
    let slowest = config
        .scenery
        .iter()
        .flat_map(|scenery| &scenery.objects)
        .filter(|object| position < object.s) // an object behind the camera is culled
        .flat_map(|object| armed_durations(object, position))
        .fold(0.0_f32, f32::max);
    MIN_DWELL_FRAMES.max((slowest / DT).ceil() as usize + SETTLE_FRAMES)
}

/// The durations (s) of this object's time-driven animations that are armed at `position`. Armed is the
/// engine's own rule: `position − object.s ≥ at`.
fn armed_durations(object: &SceneryObject, position: f32) -> impl Iterator<Item = f32> {
    let d = position - object.s;
    let springs = object
        .animate
        .iter()
        .flat_map(|a| {
            [
                &a.rotation_deg,
                &a.pitch_deg,
                &a.roll_deg,
                &a.scale,
                &a.lateral,
                &a.elevation_m,
                &a.s,
            ]
        })
        .flatten()
        .filter(move |spring| matches!(spring.driver, Driver::Time) && d >= spring.keyframes[0].at)
        .map(|spring| spring.response_duration);
    let sweeps = object
        .shape
        .iter()
        .filter_map(|shape| shape.t.as_ref())
        .filter(move |t| matches!(t.driver, Driver::Time) && d >= t.at)
        .map(|t| t.over);
    springs.chain(sweeps)
}

// ── One frame ────────────────────────────────────────────────────────────────

/// One named part of a frame: the raw 32-bit words of each list it is made of.
struct Part {
    name: &'static str,
    lists: Vec<Vec<u32>>,
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

fn floats(name: &'static str, lists: &[&[f32]]) -> Part {
    Part {
        name,
        lists: lists.iter().map(|list| bits(list)).collect(),
    }
}

/// The calls an app makes to advance one frame: `seek` per frame (EngineCanvas.svelte), then
/// `set_aspect` + `update` (webgl.ts `render()`).
fn step(engine: &mut Engine, s: f32, aspect: f32) {
    engine.seek(s);
    engine.set_aspect(aspect);
    engine.update(DT);
}

/// One frame: the app's calls, then every value `SceneRenderer.render` and its passes read.
fn frame(engine: &mut Engine, s: f32, aspect: f32) -> Vec<Part> {
    step(engine, s, aspect);

    // The fills come first: each refills its reused buffer and writes the range cache read below.
    let filled = [
        engine.fill_vertex_buffer(),
        engine.fill_field_buffer(),
        engine.fill_scenery_buffer(),
        engine.fill_text_buffer(),
    ];
    let road = engine.vertex_buffer();
    let field = engine.field_buffer();
    let scenery = engine.scenery_buffer();
    let text = engine.text_buffer();
    assert_eq!(
        filled,
        [road.len(), field.len(), scenery.len(), text.len()],
        "a refill and its allocating twin differ in length at s = {s}"
    );

    vec![
        floats("road", &[&road, &[engine.dash_anchor()]]),
        floats("field", &[&field]),
        Part {
            name: "fieldRanges",
            lists: vec![
                engine.field_draw_ranges(), // already u32
                bits(&engine.field_atlas_draw_ranges()),
            ],
        },
        floats("scenery", &[&scenery]),
        floats("text", &[&text, &engine.text_draw_ranges()]),
        floats(
            "camera",
            &[
                &engine.camera_basis(),
                &[engine.camera_depth(), engine.near_plane()],
                &engine.depth_bounds(),
                &[engine.aspect()],
            ],
        ),
        floats(
            "backdrop",
            &[&[engine.horizon_ndc_y(), engine.sky_parallax()]],
        ),
        floats("state", &[&[engine.position(), engine.time()]]),
    ]
}

/// The lists of the part called `name`.
fn lists<'a>(parts: &'a [Part], name: &str) -> &'a [Vec<u32>] {
    let found = parts.iter().find(|part| part.name == name);
    &found.expect("every frame has this part").lists
}

/// The four GL store sizes. The binding reads them once. It builds the field, scenery and text passes
/// only when their size is not 0.
fn stores(engine: &Engine) -> Part {
    let sizes = [
        engine.max_draw_bytes(),
        engine.max_field_draw_bytes(),
        engine.max_scenery_draw_bytes(),
        engine.max_text_draw_bytes(),
    ];
    Part {
        name: "stores",
        lists: vec![
            sizes
                .map(|size| u32::try_from(size).expect("a store fits u32"))
                .to_vec(),
        ],
    }
}

fn open(bin: &[u8]) -> Engine {
    Engine::from_config_bytes(bin).expect("the fixture decodes and builds")
}

/// Ride `steps` on a fresh engine and hand every frame to `visit`. Frame 0 also carries the store sizes.
fn replay(
    bin: &[u8],
    aspect: f32,
    steps: &[(Segment, f32)],
    mut visit: impl FnMut(usize, Segment, f32, &[Part]),
) {
    let mut engine = open(bin);
    for (index, &(segment, s)) in steps.iter().enumerate() {
        let mut parts = frame(&mut engine, s, aspect);
        if index == 0 {
            parts.push(stores(&engine));
        }
        visit(index, segment, s, &parts);
    }
}

// ── Digests and golden lines ─────────────────────────────────────────────────

/// FNV-1a, 64-bit, over each list's length and words. Stable across Rust releases, unlike
/// `DefaultHasher`.
fn digest(lists: &[Vec<u32>]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for list in lists {
        let length = (list.len() as u64).to_le_bytes();
        let words = list.iter().flat_map(|word| word.to_le_bytes());
        for byte in length.into_iter().chain(words) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// One golden line: `aspect frame part=values:digest …`.
fn golden_line(aspect: f32, index: usize, parts: &[Part]) -> String {
    let mut line = format!("{aspect:.4} {index:04}");
    for part in parts {
        let values: usize = part.lists.iter().map(Vec::len).sum();
        line += &format!(" {}={values}:{:016x}", part.name, digest(&part.lists));
    }
    line
}

fn golden_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/baseline")
        .join(format!("{name}.txt"))
}

/// A golden file, split into its `#` header lines and its frame lines. A missing file fails: only a
/// bless creates one.
fn read_golden(path: &Path) -> (Vec<String>, Vec<String>) {
    let text = fs::read_to_string(path).unwrap_or_else(|error| {
        panic!(
            "no golden file at {}: {error}. Record it with BASELINE_BLESS=1.",
            path.display()
        )
    });
    text.lines()
        .map(str::to_string)
        .partition(|line| line.starts_with('#'))
}

/// The machine and compiler the digests depend on.
fn platform() -> String {
    let ask = |program: &str, flag: &str| {
        Command::new(program)
            .arg(flag)
            .output()
            .ok()
            .and_then(|output| String::from_utf8(output.stdout).ok())
            .map_or_else(|| "unknown".to_string(), |text| text.trim().to_string())
    };
    format!("{} · {}", ask("uname", "-srm"), ask("rustc", "-V"))
}

fn is_on(variable: &str) -> bool {
    std::env::var(variable).is_ok_and(|value| value == "1")
}

/// Write every value of one frame as text, for a diff against the same dump from a good build.
fn dump(name: &str, aspect: f32, index: usize, parts: &[Part]) -> PathBuf {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/baseline-dump");
    fs::create_dir_all(&directory).expect("create the dump directory");
    let path = directory.join(format!("{name}-{aspect:.4}-{index:04}.txt"));
    let mut text = String::new();
    for part in parts {
        for (list, words) in part.lists.iter().enumerate() {
            for (i, &word) in words.iter().enumerate() {
                let value = f32::from_bits(word);
                text += &format!("{}[{list}][{i}] {word:08x} {value:?}\n", part.name);
            }
        }
    }
    fs::write(&path, text).expect("write the frame dump");
    path
}

// ── The check ────────────────────────────────────────────────────────────────

/// What a replay must have exercised. An empty or frozen buffer matches its own golden, so the goldens
/// alone cannot show that the gate looked at anything.
#[derive(Default)]
struct Coverage {
    field: bool,
    scenery: bool,
    text: bool,
    /// The distinct scenery digests seen inside each dwell.
    dwell_scenery: [BTreeSet<u64>; 3],
}

impl Coverage {
    fn observe(&mut self, segment: Segment, s: f32, length: f32, parts: &[Part]) {
        match segment {
            Segment::Forward => {
                assert!(
                    s >= length || !lists(parts, "road")[0].is_empty(),
                    "no road at s = {s}"
                );
                self.field |= !lists(parts, "field")[0].is_empty();
                self.scenery |= !lists(parts, "scenery")[0].is_empty();
                self.text |= !lists(parts, "text")[0].is_empty();
            }
            Segment::Dwell(i) => {
                self.dwell_scenery[i].insert(digest(lists(parts, "scenery")));
            }
            Segment::Rewind | Segment::Back => {}
        }
    }

    fn assert_complete(&self, ride: &Ride) {
        let name = ride.name;
        assert!(self.field, "{name}: the forward ride never drew the field");
        assert!(self.scenery, "{name}: the forward ride never drew scenery");
        assert_eq!(
            self.text, ride.has_text,
            "{name}: text drawn on the forward ride"
        );
        for (seen, at) in self.dwell_scenery.iter().zip(ride.dwells) {
            assert_eq!(
                seen.len(),
                1,
                "{name}: the picture changed in the dwell at s = {at}"
            );
        }
    }
}

/// The first `part=…` token on which a golden line and this run's line differ.
fn first_difference<'a>(golden: Option<&'a str>, actual: &'a str) -> (&'a str, &'a str) {
    let Some(golden) = golden else {
        return ("(the golden ends before this frame)", actual);
    };
    let mut tokens = golden.split(' ').zip(actual.split(' '));
    tokens
        .find(|(was, now)| was != now)
        .unwrap_or((golden, actual))
}

/// Ride the whole script at both aspects and compare it with the golden file, or rewrite the file under
/// `BASELINE_BLESS=1`. The coverage checks run either way, so a bless cannot record an idle replay.
fn check(ride: &Ride) {
    let config = decode_config(ride.bin).expect("the fixture decodes");
    let length = open(ride.bin).track_length();
    let steps = script(&config, length, ride.dwells);
    let path = golden_path(ride.name);
    let golden = (!is_on("BASELINE_BLESS")).then(|| read_golden(&path));

    let mut lines = Vec::with_capacity(ASPECTS.len() * steps.len());
    for aspect in ASPECTS {
        let mut coverage = Coverage::default();
        replay(ride.bin, aspect, &steps, |index, segment, s, parts| {
            coverage.observe(segment, s, length, parts);
            let actual = golden_line(aspect, index, parts);
            if let Some((header, expected)) = &golden
                && expected.get(lines.len()) != Some(&actual)
            {
                let want = expected.get(lines.len()).map(String::as_str);
                let (was, now) = first_difference(want, &actual);
                let dumped = is_on("BASELINE_DUMP").then(|| dump(ride.name, aspect, index, parts));
                panic!(
                    "{}.bin: first difference at aspect {aspect:.4}, frame {index} ({segment:?}, s = {s})\n  \
                     golden  {was}\n  now     {now}\n  dump    {dumped:?}\n{}\n# running on: {}",
                    ride.name,
                    header.join("\n"),
                    platform()
                );
            }
            lines.push(actual);
        });
        coverage.assert_complete(ride);
    }

    match golden {
        Some((_, expected)) => {
            assert_eq!(
                expected.len(),
                lines.len(),
                "{}: golden line count",
                ride.name
            );
        }
        None => {
            let header = format!(
                "# lib-baseline-gate golden for {}.bin. Only a bless rewrites it (tests/baseline_test.rs).\n\
                 # recorded on: {}\n",
                ride.name,
                platform()
            );
            fs::create_dir_all(path.parent().expect("the golden has a parent"))
                .expect("create the golden directory");
            fs::write(&path, header + &lines.join("\n") + "\n").expect("write the golden");
            eprintln!("BLESSED {} ({} frames)", path.display(), lines.len());
        }
    }
}

#[test]
fn home_frames_match_the_baseline() {
    check(&HOME);
}

#[test]
fn track_frames_match_the_baseline() {
    check(&TRACK);
}

/// The golden replay reads the allocating twins. This pins that they are what the GPU gets: the reused
/// buffer each pass uploads, on every frame of both forward rides.
#[test]
fn reused_buffers_equal_their_allocating_twins() {
    for ride in [&HOME, &TRACK] {
        let config = decode_config(ride.bin).expect("the fixture decodes");
        let mut engine = open(ride.bin);
        let steps = script(&config, engine.track_length(), ride.dwells);
        for &(_, s) in steps.iter().filter(|step| step.0 == Segment::Forward) {
            let parts = frame(&mut engine, s, ASPECTS[0]);
            let twin = |name| &lists(&parts, name)[0];
            assert_eq!(&bits(&engine.road.vbuf), twin("road"), "road at s = {s}");
            assert_eq!(
                &bits(&engine.field.as_ref().unwrap().vbuf),
                twin("field"),
                "field at s = {s}"
            );
            assert_eq!(
                &bits(&engine.scenery.as_ref().unwrap().vbuf),
                twin("scenery"),
                "scenery at s = {s}"
            );
            assert_eq!(
                // `home` has no text, so no text layer: its buffer is then the empty one.
                &bits(engine.text.as_ref().map_or(&[], |text| &text.vbuf)),
                twin("text"),
                "text at s = {s}"
            );
        }
    }
}

/// A dwell is there to watch time-driven animations from their start. The Rewind frame makes that true
/// whatever ran before it. The golden replay cannot show it: without the rewind, oscillators still move
/// in the first track dwell.
#[test]
fn every_dwell_starts_its_time_animations_at_zero() {
    for ride in [&HOME, &TRACK] {
        let config = decode_config(ride.bin).expect("the fixture decodes");
        let mut engine = open(ride.bin);
        let steps = script(&config, engine.track_length(), ride.dwells);
        let mut previous = Segment::Forward;
        for &(segment, s) in &steps {
            let before = engine.time(); // `seek` stamps a newly armed animation with this clock
            step(&mut engine, s, ASPECTS[0]);
            if matches!(segment, Segment::Dwell(_)) && segment != previous {
                let clocks: Vec<f32> = engine
                    .scenery
                    .as_ref()
                    .unwrap()
                    .triggers
                    .iter()
                    .flat_map(|slot| {
                        [
                            slot.rotation_deg,
                            slot.pitch_deg,
                            slot.roll_deg,
                            slot.scale,
                            slot.lateral,
                            slot.elevation_m,
                            slot.s,
                            slot.shape_t,
                        ]
                    })
                    .flatten()
                    .collect();
                assert_eq!(
                    !clocks.is_empty(),
                    ride.has_time_animations,
                    "{}: armed animations in the dwell at s = {s}",
                    ride.name
                );
                assert!(
                    clocks.iter().all(|&clock| clock == before),
                    "{}: the dwell at s = {s} kept an older clock",
                    ride.name
                );
            }
            previous = segment;
        }
    }
}

// ── lib-retire-animation: re-base A ──────────────────────────────────────────
//
// The Phase 1 bless is checked against the goldens it replaced (`fixtures/pre-retire/`). The old
// fixtures stop decoding in Phase 2, so the old run's dwell lengths are stated here, as measured with
// the animation-aware `dwell_frames` at commit 138a995.

const OLD_DWELL_FRAMES: [[usize; 3]; 2] = [[180, 180, 180], [240, 576, 180]]; // home, track

/// Each golden line's `part=…` tokens under its frame key: the aspect, the segment, `s`, and how many
/// earlier frames of that aspect had the same segment and `s`. The frame index is not part of the key.
fn keyed<'a>(
    golden: &'a [String],
    steps: &[(Segment, f32)],
) -> BTreeMap<(usize, String, usize), Vec<&'a str>> {
    assert_eq!(golden.len(), ASPECTS.len() * steps.len(), "the script does not fit the golden");
    let mut frames = BTreeMap::new();
    for (aspect, block) in golden.chunks(steps.len()).enumerate() {
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for (line, (segment, s)) in block.iter().zip(steps) {
            let position = format!("{segment:?} {s}");
            let nth = seen.entry(position.clone()).or_default();
            frames.insert((aspect, position, *nth), line.split(' ').skip(2).collect());
            *nth += 1;
        }
    }
    frames
}

#[test]
fn rebase_a_changes_only_animated_parts() {
    if is_on("BASELINE_BLESS") {
        return;
    }
    let name_of = |token: &str| token.split('=').next().expect("a part token").to_string();
    for (ride, old_frames) in [&HOME, &TRACK].into_iter().zip(OLD_DWELL_FRAMES) {
        let config = decode_config(ride.bin).expect("the fixture decodes");
        let length = open(ride.bin).track_length();
        let old_steps = script_with(length, ride.dwells, old_frames);
        let new_steps = script(&config, length, ride.dwells);
        let old_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tests/fixtures/pre-retire/baseline/{}.txt", ride.name));
        let old_lines = read_golden(&old_path).1;
        let new_lines = read_golden(&golden_path(ride.name)).1;
        let old = keyed(&old_lines, &old_steps);
        let new = keyed(&new_lines, &new_steps);

        let mut changed = BTreeSet::new();
        for (key, now) in &new {
            // The new dwells are no longer than the old ones, so every new frame has an old one.
            let was = old.get(key).unwrap_or_else(|| panic!("{}: no old frame {key:?}", ride.name));
            let names = |tokens: &[&str]| tokens.iter().map(|t| name_of(t)).collect::<Vec<_>>();
            assert_eq!(names(was), names(now), "{}: the parts of {key:?}", ride.name);
            let differing = was.iter().zip(now).filter(|(a, b)| a != b);
            changed.extend(differing.map(|(a, _)| name_of(a)));
        }
        let allowed = ["scenery", "text", "state"].map(str::to_string);
        assert!(
            changed.iter().all(|part| allowed.contains(part)),
            "{}: re-base A changed {changed:?}",
            ride.name
        );
        assert!(changed.contains("scenery"), "{}: nothing was re-based", ride.name);
        eprintln!("{}: {} shared frames, changed {changed:?}", ride.name, new.len());
    }
}

// ── The gate can fail ────────────────────────────────────────────────────────
//
// The two tests below change one input and require a difference. Each first runs the unchanged input as
// a control, so a stale golden cannot make them pass. A bless rewrites the golden files while tests run
// in parallel, so under `BASELINE_BLESS=1` they do nothing.

/// The golden lines of a run of `steps` at one aspect.
fn lines_of(bin: &[u8], aspect: f32, steps: &[(Segment, f32)]) -> Vec<String> {
    let mut lines = Vec::with_capacity(steps.len());
    replay(bin, aspect, steps, |index, _, _, parts| {
        lines.push(golden_line(aspect, index, parts));
    });
    lines
}

/// The names of the parts that differ anywhere between two runs of golden lines.
fn differing_parts<'a>(golden: &'a [String], run: &[String]) -> BTreeSet<&'a str> {
    assert_eq!(golden.len(), run.len(), "the runs have different lengths");
    let mut names = BTreeSet::new();
    for (was, now) in golden.iter().zip(run) {
        assert_eq!(was.split(' ').count(), now.split(' ').count(), "{now}");
        let changed = was.split(' ').zip(now.split(' ')).filter(|(a, b)| a != b);
        names.extend(changed.filter_map(|(a, _)| a.split('=').next()));
    }
    names
}

#[test]
fn baseline_detects_a_moved_object() {
    if is_on("BASELINE_BLESS") {
        return;
    }
    let mut config = decode_config(TRACK.bin).expect("the fixture decodes");
    let length = open(TRACK.bin).track_length();
    let mut steps = script(&config, length, TRACK.dwells);
    steps.retain(|step| step.0 == Segment::Forward);
    // The forward ride at the first aspect is the first block of the golden file.
    let golden = read_golden(&golden_path(TRACK.name)).1;
    let golden = &golden[..steps.len()];

    // Control: re-encoding gives different bytes, so it must be shown to give the same frames.
    let unmoved = encode_config(&config).expect("the config encodes");
    assert_eq!(
        differing_parts(golden, &lines_of(&unmoved, ASPECTS[0], &steps)),
        BTreeSet::new(),
        "re-encoding alone changed the frames"
    );

    // Move one visible object that nothing animates by 1 cm.
    let objects = &mut config
        .scenery
        .as_mut()
        .expect("track.bin has scenery")
        .objects;
    let index = objects
        .iter()
        .position(|o| o.animate.is_none() && o.oscillate.is_none() && o.shape.is_none() && o.scale != 0.0)
        .expect("track.bin has a static object");
    let before = objects[index].s;
    objects[index].s += 0.01;
    let moved = encode_config(&config).expect("the moved config encodes");
    let read_back = decode_config(&moved).expect("the moved bytes decode");
    let after = read_back.scenery.expect("scenery survives").objects[index].s;
    assert_ne!(before, after, "the wire format lost the 1 cm move");

    assert_eq!(
        differing_parts(golden, &lines_of(&moved, ASPECTS[0], &steps)),
        BTreeSet::from(["scenery"]),
        "a moved object must change the scenery part and no other"
    );
}

#[test]
fn baseline_detects_a_changed_aspect() {
    if is_on("BASELINE_BLESS") {
        return;
    }
    let golden = read_golden(&golden_path(TRACK.name)).1;
    let golden = &golden[..1];
    let first = [(Segment::Forward, 0.0)];

    let same = lines_of(TRACK.bin, ASPECTS[0], &first);
    assert_eq!(differing_parts(golden, &same), BTreeSet::new(), "control");

    let wider = ASPECTS[0] + 1e-6;
    assert_ne!(wider, ASPECTS[0], "the step is below f32 precision");
    let changed = lines_of(TRACK.bin, wider, &first);
    assert!(differing_parts(golden, &changed).contains("camera"));
}
