//! SCENERY wire — the SCENERY (tag 4) section codecs: the atlas grid, the sprites, the
//! objects and their animation channels (spring, LFO, shape — via the anim/ bundles).

use crate::anim::schema::{
    Oscillation, PropKind, SceneryAnimation, SceneryOscillation, SceneryShape, ShapeParam,
    Waveform,
};
use crate::anim::wire::{
    driver_bit, driver_from, read_binding, read_prop_anim, shape_var_byte, write_program,
    write_prop_anim,
};
use crate::base::atlas::AtlasGrid;
use crate::base::varint::write_uvarint;
use crate::base::wire::{
    put_grain, qd, qm, qo, qs, write_f32, write_u16, Grain, Reader, WireError, SECTION_VERSION_V2,
};
use crate::layers::scenery::schema::{PlacedObject, SceneryAsset, SceneryConfig, SceneryObject, Sprite};


fn slot_grain(kind: PropKind) -> Grain {
    match kind {
        PropKind::RotationDeg | PropKind::PitchDeg | PropKind::RollDeg => Grain::Degree,
        PropKind::Scale => Grain::F32,
        PropKind::Lateral | PropKind::ElevationM | PropKind::S => Grain::Metre,
    }
}

pub(crate) fn write_scenery(buf: &mut Vec<u8>, scenery: &SceneryConfig) {
    let atlas = &scenery.atlas;
    write_uvarint(buf, atlas.cols);
    write_uvarint(buf, atlas.rows);
    write_uvarint(buf, atlas.px_width);
    write_uvarint(buf, atlas.px_height);

    write_uvarint(buf, scenery.sprites.len() as u32);
    for sprite in &scenery.sprites {
        write_u16(buf, sprite.sprite);
        qm(buf, sprite.world_size[0]);
        qm(buf, sprite.world_size[1]);
        write_uvarint(buf, sprite.cell_span[0]);
        write_uvarint(buf, sprite.cell_span[1]);
    }

    write_uvarint(buf, scenery.objects.len() as u32);
    // Deterministic order: sort by `s` (`total_cmp`, matching `validate_scenery`) so the Δ-`s` stays
    // small/non-negative and the engine's construction re-sort is a no-op (determinism, §11).
    let mut order: Vec<&SceneryObject> = scenery.objects.iter().collect();
    order.sort_by(|a, b| a.s.total_cmp(&b.s));
    let mut prev_s = 0.0;
    for object in order {
        write_object(buf, object, prev_s);
        prev_s = object.s;
    }
}

/// The section layout version a scenery config needs (lib-world-objects Phase 3): version 2 when
/// the placed part is present (assets or placed entries), version 1 otherwise — so a committed
/// version-1 track re-encodes byte-identical. The reader accepts both for this tag.
pub(crate) fn section_version(scenery: &SceneryConfig) -> u8 {
    if scenery.assets.is_empty() && scenery.placed.is_empty() {
        crate::base::wire::SECTION_VERSION_V1
    } else {
        SECTION_VERSION_V2
    }
}

/// The placed part (lib-world-objects, Decision 1): the asset table (the looks), then the placed
/// entries in track order (the block's record order, Decision 7). Written ONLY by a version-2
/// section (`section_version`).
pub(crate) fn write_scenery_placed(buf: &mut Vec<u8>, scenery: &SceneryConfig) {
    write_uvarint(buf, scenery.assets.len() as u32);
    for asset in &scenery.assets {
        write_u16(buf, asset.cell);
        write_uvarint(buf, asset.cell_span[0]);
        write_uvarint(buf, asset.cell_span[1]);
    }
    write_uvarint(buf, scenery.placed.len() as u32);
    for placed in &scenery.placed {
        write_u16(buf, placed.asset);
        qo(buf, placed.rotation_origin[0]);
        qo(buf, placed.rotation_origin[1]);
    }
}

fn write_object(buf: &mut Vec<u8>, object: &SceneryObject, prev_s: f32) {
    let has_elevation = object.elevation_m != 0.0;
    let has_scale = object.scale != 1.0;
    let has_rotation = object.rotation_deg != 0.0;
    let has_pitch = object.pitch_deg != 0.0;
    let has_roll = object.roll_deg != 0.0;
    let has_origin = object.rotation_origin != [0.5, 0.0];
    let header = u8::from(object.animate.is_some())
        | (u8::from(object.oscillate.is_some()) << 1)
        | (u8::from(object.shape.is_some()) << 2)
        | (u8::from(has_elevation) << 3)
        | (u8::from(has_scale) << 4)
        | (u8::from(has_rotation) << 5)
        | (u8::from(has_pitch) << 6)
        | (u8::from(has_roll) << 7);
    // The first header byte's 8 bits are all used, so the pivot's presence flag rides a SECOND header
    // byte — bit0 = hasOrigin, bits1-7 reserved for the next single-flag addition.
    let header2 = u8::from(has_origin);
    buf.push(header);
    buf.push(header2);
    write_u16(buf, object.sprite);
    qm(buf, object.s - prev_s); // delta from the previous (sorted) object
    qm(buf, object.lateral);
    if has_elevation {
        qm(buf, object.elevation_m);
    }
    if has_scale {
        write_f32(buf, object.scale); // the ONE non-quantized scalar
    }
    if has_rotation {
        qd(buf, object.rotation_deg);
    }
    if has_pitch {
        qd(buf, object.pitch_deg);
    }
    if has_roll {
        qd(buf, object.roll_deg);
    }
    // The pivot, in struct field order (right after roll_deg, before animate). `qo` is the
    // divider_color u8-fraction idiom, re-tuned to scale 254 so the studio's 3x3 anchor-grid points
    // ({0,0.5,1}^2) round-trip byte-exact (config-wire-rotation-origin.md's derivation).
    if has_origin {
        qo(buf, object.rotation_origin[0]);
        qo(buf, object.rotation_origin[1]);
    }
    if let Some(animate) = &object.animate {
        write_animate(buf, animate);
    }
    if let Some(oscillate) = &object.oscillate {
        write_oscillate(buf, oscillate);
    }
    if let Some(shape) = &object.shape {
        write_shape(buf, shape);
    }
}

fn write_animate(buf: &mut Vec<u8>, animate: &SceneryAnimation) {
    let mut mask = 0u8;
    for (bit, &kind) in PropKind::ALL.iter().enumerate() {
        if animate.get(kind).is_some() {
            mask |= 1 << bit;
        }
    }
    buf.push(mask);
    for &kind in PropKind::ALL.iter() {
        if let Some(anim) = animate.get(kind) {
            write_prop_anim(buf, anim, slot_grain(kind));
        }
    }
}

fn waveform_bit(waveform: Waveform) -> u8 {
    match waveform {
        Waveform::Sine => 0,
        Waveform::Triangle => 1,
    }
}
fn write_oscillate(buf: &mut Vec<u8>, oscillate: &SceneryOscillation) {
    // 6 slots — `PropKind::ALL[..6]` is exactly [rot, pitch, roll, scale, lateral, elev]; `s` is not
    // oscillatable (OQ5) and never appears here.
    let mut mask = 0u8;
    for (bit, &kind) in PropKind::ALL[..6].iter().enumerate() {
        if oscillate.get(kind).is_some() {
            mask |= 1 << bit;
        }
    }
    buf.push(mask);
    for &kind in PropKind::ALL[..6].iter() {
        if let Some(osc) = oscillate.get(kind) {
            let flags = waveform_bit(osc.waveform) | (u8::from(osc.phase != 0.0) << 1);
            buf.push(flags);
            put_grain(buf, slot_grain(kind), osc.amplitude);
            qs(buf, osc.period);
            if osc.phase != 0.0 {
                qs(buf, osc.phase);
            }
        }
    }
}

fn write_shape(buf: &mut Vec<u8>, shape: &SceneryShape) {
    let flags = u8::from(shape.t.is_some())
        | (u8::from(shape.s.is_some()) << 1)
        | (u8::from(shape.lateral.is_some()) << 2)
        | (u8::from(shape.elevation_m.is_some()) << 3);
    buf.push(flags);
    if let Some(param) = &shape.t {
        buf.push(driver_bit(param.driver) | (u8::from(param.looped) << 1));
        write_f32(buf, param.range[0]);
        write_f32(buf, param.range[1]);
        qm(buf, param.over);
        qm(buf, param.at);
    }
    for binding in [&shape.s, &shape.lateral, &shape.elevation_m]
        .into_iter()
        .flatten()
    {
        buf.push(shape_var_byte(binding.x));
        write_program(buf, &binding.program);
    }
}

pub(crate) fn read_scenery(
    reader: &mut Reader,
    version: u8,
) -> Result<SceneryConfig, WireError> {
    let atlas = AtlasGrid {
        cols: reader.uvarint()?,
        rows: reader.uvarint()?,
        px_width: reader.uvarint()?,
        px_height: reader.uvarint()?,
    };

    let sprite_count = reader.uvarint()? as usize;
    let mut sprites = Vec::new();
    for _ in 0..sprite_count {
        let sprite = reader.u16()?;
        let world_size = [reader.qm()?, reader.qm()?];
        let cell_span = [reader.uvarint()?, reader.uvarint()?];
        sprites.push(Sprite {
            sprite,
            world_size,
            cell_span,
        });
    }

    let object_count = reader.uvarint()? as usize;
    let mut objects = Vec::new();
    let mut prev_s = 0.0;
    for _ in 0..object_count {
        let object = read_object(reader, prev_s)?;
        prev_s = object.s;
        objects.push(object);
    }

    Ok(SceneryConfig {
        atlas,
        sprites,
        objects,
        // lib-world-objects: the placed part rides a version-2 section (assets, then placed entries
        // in track order); a version-1 section has none.
        assets: if version >= 2 {
            let asset_count = reader.uvarint()? as usize;
            let mut assets = Vec::new();
            for _ in 0..asset_count {
                let cell = reader.u16()?;
                let cell_span = [reader.uvarint()?, reader.uvarint()?];
                assets.push(SceneryAsset { cell, cell_span });
            }
            assets
        } else {
            Vec::new()
        },
        placed: if version >= 2 {
            let placed_count = reader.uvarint()? as usize;
            let mut placed = Vec::new();
            for _ in 0..placed_count {
                let asset = reader.u16()?;
                let rotation_origin = [reader.qo()?, reader.qo()?];
                placed.push(PlacedObject {
                    asset,
                    rotation_origin,
                });
            }
            placed
        } else {
            Vec::new()
        },
    })
}

fn read_object(reader: &mut Reader, prev_s: f32) -> Result<SceneryObject, WireError> {
    let header = reader.u8()?;
    let header2 = reader.u8()?; // bit0 = hasOrigin, bits1-7 reserved
    let sprite = reader.u16()?;
    let s = prev_s + reader.qm()?;
    let lateral = reader.qm()?;
    let elevation_m = if header & 0b1000 != 0 {
        reader.qm()?
    } else {
        0.0
    };
    let scale = if header & 0b1_0000 != 0 {
        reader.f32()?
    } else {
        1.0
    };
    let rotation_deg = if header & 0b10_0000 != 0 {
        reader.qd()?
    } else {
        0.0
    };
    let pitch_deg = if header & 0b100_0000 != 0 {
        reader.qd()?
    } else {
        0.0
    };
    let roll_deg = if header & 0b1000_0000 != 0 {
        reader.qd()?
    } else {
        0.0
    };
    // Reconstructs the raw decoded value only — NOT range-checked here. A hostile/out-of-[0,1] byte
    // (e.g. 255 → ~1.0039) passes through unmodified; the EXISTING SceneryError::Origin (SCENERY_ORIGIN)
    // in from_parts's validate_scenery catches it downstream, identically for both constructors — the
    // fields/E1-E5 convergence-not-duplication precedent (config-wire-rotation-origin.md § Decision).
    let rotation_origin = if header2 & 0b1 != 0 {
        [reader.qo()?, reader.qo()?]
    } else {
        [0.5, 0.0]
    };
    let animate = if header & 0b1 != 0 {
        Some(read_animate(reader)?)
    } else {
        None
    };
    let oscillate = if header & 0b10 != 0 {
        Some(read_oscillate(reader)?)
    } else {
        None
    };
    let shape = if header & 0b100 != 0 {
        Some(read_shape(reader)?)
    } else {
        None
    };
    Ok(SceneryObject {
        s,
        lateral,
        sprite,
        elevation_m,
        scale,
        rotation_deg,
        pitch_deg,
        roll_deg,
        rotation_origin,
        animate,
        oscillate,
        shape,
    })
}

fn read_animate(reader: &mut Reader) -> Result<SceneryAnimation, WireError> {
    let mask = reader.u8()?;
    let mut animate = SceneryAnimation::default();
    for (bit, &kind) in PropKind::ALL.iter().enumerate() {
        if mask & (1 << bit) != 0 {
            *animate.get_mut(kind) = Some(read_prop_anim(reader, slot_grain(kind))?);
        }
    }
    Ok(animate)
}

fn read_oscillate(reader: &mut Reader) -> Result<SceneryOscillation, WireError> {
    let mask = reader.u8()?;
    let mut oscillate = SceneryOscillation::default();
    for (bit, &kind) in PropKind::ALL[..6].iter().enumerate() {
        if mask & (1 << bit) == 0 {
            continue;
        }
        let flags = reader.u8()?;
        let waveform = waveform_from(flags);
        let amplitude = reader.get_grain(slot_grain(kind))?;
        let period = reader.qs()?;
        let phase = if flags & 0b10 != 0 { reader.qs()? } else { 0.0 };
        let osc = Oscillation {
            waveform,
            amplitude,
            period,
            phase,
        };
        match kind {
            PropKind::RotationDeg => oscillate.rotation_deg = Some(osc),
            PropKind::PitchDeg => oscillate.pitch_deg = Some(osc),
            PropKind::RollDeg => oscillate.roll_deg = Some(osc),
            PropKind::Scale => oscillate.scale = Some(osc),
            PropKind::Lateral => oscillate.lateral = Some(osc),
            PropKind::ElevationM => oscillate.elevation_m = Some(osc),
            PropKind::S => {} // unreachable — `ALL[..6]` excludes S
        }
    }
    Ok(oscillate)
}

fn read_shape(reader: &mut Reader) -> Result<SceneryShape, WireError> {
    let flags = reader.u8()?;
    let mut shape = SceneryShape::default();
    if flags & 0b1 != 0 {
        let param_flags = reader.u8()?;
        let range = [reader.f32()?, reader.f32()?];
        let over = reader.qm()?;
        let at = reader.qm()?;
        shape.t = Some(ShapeParam {
            range,
            driver: driver_from(param_flags),
            at,
            over,
            looped: param_flags & 0b10 != 0,
        });
    }
    if flags & 0b10 != 0 {
        shape.s = Some(read_binding(reader)?);
    }
    if flags & 0b100 != 0 {
        shape.lateral = Some(read_binding(reader)?);
    }
    if flags & 0b1000 != 0 {
        shape.elevation_m = Some(read_binding(reader)?);
    }
    Ok(shape)
}

fn waveform_from(flags: u8) -> Waveform {
    if flags & 1 == 1 {
        Waveform::Triangle
    } else {
        Waveform::Sine
    }
}
