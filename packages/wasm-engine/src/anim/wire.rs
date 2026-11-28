//! ANIM wire — the animation codecs BOTH the scenery and the text sections call (the
//! shared leaves): the spring-chain codec, the compiled-program codec, and the byte
//! mappings. WIRE-vs-STRUCT: the Rust `PropertyAnimation` is always a desugared keyframe
//! chain (`decode.rs`: legacy `{from,to,at}` → the `n = 1` chain), so the wire carries the
//! chain form only. `ShapeBinding` holds a COMPILED `ExprProgram`, never the source string
//! ("the string never lives in the engine", `expr.rs`), so the wire carries the compiled
//! program (opcodes + `Push` f32 + `spelling`; `depth` is re-derived, so a hostile blob
//! can't assert a false one).

use crate::anim::schema::{
    Driver, Keyframe, KEYFRAMES_MAX, Preset, PropertyAnimation, ShapeBinding, ShapeVar,
};
use crate::base::expr::{self, ExprProgram, Instr, VarSpelling};
use crate::base::varint::write_uvarint;
use crate::base::wire::{put_grain, qm, qs, write_f32, Grain, Reader, WireError};

// `PropertyAnimation` defaults — the SAME literals `decode.rs` applies (a drift here silently corrupts the
// spring feel). Elided from the wire when unchanged, restored on decode.
const DEFAULT_RESPONSE_DISTANCE: f32 = 15.0;
const DEFAULT_RESPONSE_DURATION: f32 = 1.0;

pub(crate) fn write_prop_anim(buf: &mut Vec<u8>, anim: &PropertyAnimation, grain: Grain) {
    let n = anim.n as usize;
    let is_multi = n > 1;
    let has_resp_dist = anim.response_distance != DEFAULT_RESPONSE_DISTANCE;
    let has_resp_dur = anim.response_duration != DEFAULT_RESPONSE_DURATION;
    let flags = driver_bit(anim.driver)
        | (preset_bits(anim.preset) << 1)
        | (u8::from(is_multi) << 3)
        | (u8::from(has_resp_dist) << 4)
        | (u8::from(has_resp_dur) << 5);
    buf.push(flags);
    put_grain(buf, grain, anim.from);
    // `n = 1` (the common / legacy-desugared case) skips the count byte; a multi-keyframe chain writes it.
    if is_multi {
        write_uvarint(buf, anim.n as u32);
    }
    let at_is_seconds = matches!(anim.driver, Driver::Time);
    for keyframe in &anim.keyframes[..n] {
        if at_is_seconds {
            qs(buf, keyframe.at);
        } else {
            qm(buf, keyframe.at);
        }
        put_grain(buf, grain, keyframe.value);
    }
    if has_resp_dist {
        qm(buf, anim.response_distance);
    }
    if has_resp_dur {
        qs(buf, anim.response_duration);
    }
}

/// Serialize a compiled expression: `spelling` byte + instr count + each instr's opcode (a `Push` carries
/// its `f32`). `depth` is NOT written — `decode` re-derives + re-proves it (a hostile blob can't assert a
/// false depth). See the module doc's wire-vs-struct note.
pub(crate) fn write_program(buf: &mut Vec<u8>, program: &ExprProgram) {
    buf.push(spelling_byte(program.spelling));
    write_uvarint(buf, program.instrs.len() as u32);
    for &instr in &program.instrs {
        buf.push(instr_opcode(instr));
        if let Instr::Push(value) = instr {
            write_f32(buf, value);
        }
    }
}

pub(crate) fn driver_bit(driver: Driver) -> u8 {
    match driver {
        Driver::Distance => 0,
        Driver::Time => 1,
    }
}
fn preset_bits(preset: Preset) -> u8 {
    match preset {
        Preset::Gentle => 0,
        Preset::Wobbly => 1,
        Preset::Stiff => 2,
        Preset::NoWobble => 3,
    }
}
pub(crate) fn shape_var_byte(var: ShapeVar) -> u8 {
    match var {
        ShapeVar::T => 0,
        ShapeVar::Position => 1,
    }
}
fn spelling_byte(spelling: Option<VarSpelling>) -> u8 {
    match spelling {
        None => 0,
        Some(VarSpelling::X) => 1,
        Some(VarSpelling::T) => 2,
        Some(VarSpelling::S) => 3,
    }
}
fn instr_opcode(instr: Instr) -> u8 {
    match instr {
        Instr::Push(_) => 0,
        Instr::LoadVar => 1,
        Instr::Add => 2,
        Instr::Sub => 3,
        Instr::Mul => 4,
        Instr::Div => 5,
        Instr::Pow => 6,
        Instr::Neg => 7,
        Instr::Sin => 8,
        Instr::Cos => 9,
        Instr::Sqrt => 10,
        Instr::Abs => 11,
        Instr::Exp => 12,
        Instr::Sign => 13,
        Instr::Max => 14,
        Instr::Min => 15,
        Instr::Step => 16,
        Instr::Mix => 17,
        Instr::Clamp => 18,
        Instr::Select => 19,
    }
}

pub(crate) fn read_prop_anim(reader: &mut Reader, grain: Grain) -> Result<PropertyAnimation, WireError> {
    let flags = reader.u8()?;
    let driver = driver_from(flags);
    let preset = preset_from(flags >> 1);
    let is_multi = flags & 0b1000 != 0;
    let has_resp_dist = flags & 0b1_0000 != 0;
    let has_resp_dur = flags & 0b10_0000 != 0;
    let from = reader.get_grain(grain)?;

    let n = if is_multi {
        let count = reader.uvarint()? as usize;
        // Bound before writing into the fixed `[Keyframe; KEYFRAMES_MAX]` — a hostile `n` cannot overrun.
        if count == 0 || count > KEYFRAMES_MAX {
            return Err(WireError::Truncated(reader.i));
        }
        count
    } else {
        1
    };
    let at_is_seconds = matches!(driver, Driver::Time);
    let mut keyframes = [Keyframe {
        at: 0.0,
        value: 0.0,
    }; KEYFRAMES_MAX];
    for slot in keyframes.iter_mut().take(n) {
        let at = if at_is_seconds {
            reader.qs()?
        } else {
            reader.qm()?
        };
        let value = reader.get_grain(grain)?;
        *slot = Keyframe { at, value };
    }
    let response_distance = if has_resp_dist {
        reader.qm()?
    } else {
        DEFAULT_RESPONSE_DISTANCE
    };
    let response_duration = if has_resp_dur {
        reader.qs()?
    } else {
        DEFAULT_RESPONSE_DURATION
    };
    Ok(PropertyAnimation {
        driver,
        from,
        keyframes, // unused slots `[n..]` stay canonically {0,0} — matches `decode.rs`
        n: n as u8,
        preset,
        response_distance,
        response_duration,
        boundaries: [(0.0, 0.0); KEYFRAMES_MAX], // derived state, filled by `SceneryLayer::new` (never on the wire)
    })
}

pub(crate) fn read_binding(reader: &mut Reader) -> Result<ShapeBinding, WireError> {
    let x = match reader.u8()? {
        0 => ShapeVar::T,
        1 => ShapeVar::Position,
        _ => return Err(WireError::BadProgram(reader.i)),
    };
    Ok(ShapeBinding {
        x,
        program: read_program(reader)?,
    })
}

/// Deserialize a compiled expression and RE-PROVE it stack-safe — the untrusted-instrs hardening. The
/// instr count is capped at `MAX_INSTRS` before allocating; each opcode is validated in range; then
/// `expr::validate_program` re-derives the depth and rejects any stream that would underflow / overflow
/// `eval_expr` per frame (a false `depth` a hostile blob might have claimed is never trusted — it is
/// recomputed).
fn read_program(reader: &mut Reader) -> Result<ExprProgram, WireError> {
    let spelling = match reader.u8()? {
        0 => None,
        1 => Some(VarSpelling::X),
        2 => Some(VarSpelling::T),
        3 => Some(VarSpelling::S),
        _ => return Err(WireError::BadProgram(reader.i)),
    };
    let count = reader.uvarint()? as usize;
    if count > expr::MAX_INSTRS {
        return Err(WireError::BadProgram(reader.i));
    }
    let mut instrs = Vec::with_capacity(count);
    for _ in 0..count {
        instrs.push(read_instr(reader)?);
    }
    let depth = expr::validate_program(&instrs).ok_or(WireError::BadProgram(reader.i))?;
    Ok(ExprProgram {
        instrs,
        depth,
        spelling,
    })
}

fn read_instr(reader: &mut Reader) -> Result<Instr, WireError> {
    let opcode = reader.u8()?;
    Ok(match opcode {
        0 => Instr::Push(reader.f32()?),
        1 => Instr::LoadVar,
        2 => Instr::Add,
        3 => Instr::Sub,
        4 => Instr::Mul,
        5 => Instr::Div,
        6 => Instr::Pow,
        7 => Instr::Neg,
        8 => Instr::Sin,
        9 => Instr::Cos,
        10 => Instr::Sqrt,
        11 => Instr::Abs,
        12 => Instr::Exp,
        13 => Instr::Sign,
        14 => Instr::Max,
        15 => Instr::Min,
        16 => Instr::Step,
        17 => Instr::Mix,
        18 => Instr::Clamp,
        19 => Instr::Select,
        _ => return Err(WireError::BadProgram(reader.i)),
    })
}

pub(crate) fn driver_from(flags: u8) -> Driver {
    if flags & 1 == 1 {
        Driver::Time
    } else {
        Driver::Distance
    }
}
fn preset_from(bits: u8) -> Preset {
    match bits & 3 {
        0 => Preset::Gentle,
        1 => Preset::Wobbly,
        2 => Preset::Stiff,
        _ => Preset::NoWobble,
    }
}
