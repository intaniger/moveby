//! Shared byte-varint primitives for the raw-byte config codec (`config_wire`): an 8-bit LEB128
//! unsigned and zig-zag signed varint, plus the `zigzag` DECODE step hoisted from `polyline.rs` so the
//! two codecs share ONE copy of the sign-mapping (DRY at 2 sites — [[feedback-dry-worth-scales-with-site-count]]).
//!
//! CONTRAST with `polyline::read_varint` — a real one, no longer a hardening gap: that reader packs
//! 5 data bits into each printable-ASCII byte to live inside a JSON *string*, and it cannot return a
//! typed error (its callers hand back a plain Vec), so a malformed varint ENDS THE DECODE there —
//! the same fail-soft a truncated string always had — where THESE readers answer with `None` for the
//! caller to map to a fail-loud wire error. Both are bounded the same way now: `read_uvarint` caps at
//! 5 bytes, `polyline::read_varint` at 13 chunks, and neither ever indexes past the buffer or shifts
//! past 64 bits (Core Principle 3 / PRINCIPLES §7).

/// Zig-zag DECODE: map an unsigned varint value back to signed (even → +acc/2, odd → −(acc+1)/2).
/// Hoisted verbatim from `polyline.rs`; the ENCODE twin is `zigzag_encode`.
pub(crate) fn zigzag(acc: i64) -> i64 {
    if acc & 1 == 1 {
        -(acc + 1) >> 1
    } else {
        acc >> 1
    }
}

/// Zig-zag ENCODE: map a signed value into the unsigned varint domain (`n<<1 ^ n>>63`), the inverse of
/// `zigzag`. Small magnitudes stay small (±k → 2k or 2k−1), which is the whole point of zig-zag over
/// two's-complement for a LEB128 that must not blow a small negative up to 10 bytes.
pub(crate) fn zigzag_encode(n: i64) -> u64 {
    ((n << 1) ^ (n >> 63)) as u64
}

/// Append `n` as an 8-bit LEB128 unsigned varint (7 data bits/byte, MSB = continuation). `u32` domain:
/// every wire count / length / zig-zagged quantum fits u32 (the widest is a zig-zagged i32 ⇒ ≤ 5 bytes).
pub(crate) fn write_uvarint(buf: &mut Vec<u8>, mut n: u32) {
    while n >= 0x80 {
        buf.push((n as u8 & 0x7f) | 0x80);
        n >>= 7;
    }
    buf.push(n as u8);
}

/// Read an 8-bit LEB128 unsigned varint at `bytes[*i]`, advancing `*i`. Returns `None` — NEVER panics —
/// on TRUNCATION (continuation bit set, buffer ends) OR OVER-LENGTH (a 6th continuation byte, or a value
/// past `u32::MAX`): a hostile blob padding a varint to shift past 32 bits is rejected, not wrapped. The
/// adversarial contrast to `polyline::read_varint`, whose `shift` grows unbounded.
pub(crate) fn read_uvarint(bytes: &[u8], i: &mut usize) -> Option<u32> {
    let mut acc: u64 = 0;
    let mut shift = 0u32;
    // A u32 LEB128 is at most ⌈32/7⌉ = 5 bytes; a 6th continued byte is over-length ⇒ reject.
    for _ in 0..5 {
        let byte = *bytes.get(*i)?; // None ⇒ truncated mid-varint
        *i += 1;
        acc |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return u32::try_from(acc).ok(); // 5th-byte overspill past u32::MAX ⇒ None
        }
        shift += 7;
    }
    None // 5 bytes, all continued ⇒ over-length
}

/// Append a signed value as zig-zag + 8-bit LEB128 (the fixed-point quantum wire). `i32` domain: a
/// quantized metre/degree/second quantum fits i32 (a 21 000 km route in cm ≈ 2.1e9 < `i32::MAX`).
pub(crate) fn write_svarint(buf: &mut Vec<u8>, n: i32) {
    write_uvarint(buf, zigzag_encode(i64::from(n)) as u32);
}

/// Read a zig-zag + 8-bit-LEB128 signed varint. `None` (never panic) on truncation / over-length; the
/// u32-domain value is re-decoded through the shared `zigzag`, then narrowed to i32 (round-trips the
/// full i32 range: `u32::MAX` ⇒ `i32::MIN`).
pub(crate) fn read_svarint(bytes: &[u8], i: &mut usize) -> Option<i32> {
    let u = read_uvarint(bytes, i)?;
    Some(zigzag(i64::from(u)) as i32)
}
