//! The bounds a body is held to before it is parsed: its size and its nesting depth.
//!
//! Pattern: Guard (cheap checks that run first, so a hostile body never reaches the parser).

use std::io::Read as IoRead;

use crate::ReadProblem;

pub(crate) fn bounded(body: &mut dyn IoRead, limit: u64) -> Result<Vec<u8>, ReadProblem> {
    let mut buf = Vec::new();
    // One byte more than the limit tells "over the bound" from "exactly at it".
    body.take(limit.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|_| ReadProblem::Io)?;
    if u64::try_from(buf.len()).map_or(true, |n| n > limit) {
        return Err(ReadProblem::TooLarge);
    }
    Ok(buf)
}

/// The nesting depth of the JSON text, counted without parsing it (so a deep text is refused before `serde_json` recurses).
pub(crate) fn depth_of(bytes: &[u8]) -> usize {
    let (mut depth, mut deepest, mut in_text, mut escaped) = (0_usize, 0_usize, false, false);
    for &b in bytes {
        if in_text {
            match (escaped, b) {
                (true, _) => escaped = false,
                (false, b'\\') => escaped = true,
                (false, b'"') => in_text = false,
                _ => {}
            }
            continue;
        }
        match b {
            b'"' => in_text = true,
            b'{' | b'[' => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}
