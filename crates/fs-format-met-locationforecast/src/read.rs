//! Reading the compact answer into samples.
//!
//! Pattern: Tolerant Reader behind a strict gate (the structure check and every ceiling come first; then only the parts the table names are
//! looked at, an unknown part is ignored) + Adapter (bytes in, value objects out). Pure: no clock, no network, no store. The point the answer
//! echoes is only compared with the requested cell and dropped; it is never part of the result.

use std::io::Read as IoRead;

use fs_kernel_types::contract_name::CheckedName as _;
use fs_kernel_types::{Decimal, GeoPoint, Measure, Utc};
use fs_kernel_weather_source::{Cell, Reading, Sample, WeatherCode};
use serde_json::Value;

use crate::{ReadProblem, Table};

/// What the reader gives: the instant the data was made and the samples in time order. No point, no cell.
#[derive(Debug)]
pub struct Read {
    /// `properties.meta.updated_at`; the receiving end clamps a future one to now.
    pub issued: Utc,
    /// The samples in the order of the answer (strictly rising time is the check of `Forecast::new`, not of this reader).
    pub samples: Vec<Sample>,
    /// How many time steps `Sample::new` refused (no reading and no code, a quantity twice): counted so a notice can say it.
    pub dropped: usize,
}

/// The ceiling the host hands in. The effective ceiling on bytes is the minimum of this and the table's (data may only lower it).
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// At most this many bytes are read.
    pub bytes: u64,
}

fn bounded(body: &mut dyn IoRead, limit: u64) -> Result<Vec<u8>, ReadProblem> {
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
fn depth_of(bytes: &[u8]) -> usize {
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

fn reading_at(step: &Value, part: &str, name: &str, table: &Table) -> Option<Reading> {
    let details = step.pointer(&format!("/data/{part}/details"))?;
    let number = details.get(name)?.as_number()?;
    let quantity = table
        .places()
        .iter()
        .find(|p| p.quantity.as_str() == name)?
        .quantity
        .clone();
    let unit = table.vocabulary().unit_of(&quantity)?.clone();
    Some(Reading::new(
        quantity,
        Measure::new(Decimal::parse(&number.to_string()).ok()?, unit),
    ))
}

fn code_at(step: &Value, table: &Table) -> Option<WeatherCode> {
    ["next_1_hours", "next_6_hours", "next_12_hours"]
        .iter()
        .find_map(|part| {
            let symbol = step
                .pointer(&format!("/data/{part}/summary/symbol_code"))?
                .as_str()?;
            table.code_of(symbol)
        })
}

/// The structure check: the shape of MET's compact answer, nothing else passes.
fn shaped(root: &Value) -> bool {
    root.get("type").and_then(Value::as_str) == Some("Feature")
        && root.pointer("/geometry/type").and_then(Value::as_str) == Some("Point")
        && root
            .pointer("/properties/meta/units")
            .is_some_and(Value::is_object)
        && root
            .pointer("/properties/timeseries")
            .is_some_and(Value::is_array)
}

/// The echoed point lies inside `requested`; a point that is missing or does not read is wrong, too.
fn inside(root: &Value, requested: &Cell) -> bool {
    let Some([lon, lat]) = root
        .pointer("/geometry/coordinates")
        .and_then(Value::as_array)
        .map(|c| {
            [
                c.first().and_then(Value::as_f64),
                c.get(1).and_then(Value::as_f64),
            ]
        })
        .and_then(|[lon, lat]| Some([lon?, lat?]))
    else {
        return false;
    };
    GeoPoint::new(lat, lon, None, None).is_ok_and(|p| Cell::of(&p, requested.grid()) == *requested)
}

/// A unit word of the answer that differs from the table is refused, never converted.
fn units_agree(root: &Value, table: &Table) -> bool {
    table.places().iter().all(|p| {
        root.pointer(&format!("/properties/meta/units/{}", p.quantity.as_str()))
            .is_none_or(|u| u.as_str() == Some(p.answer_unit.as_str()))
    })
}

/// Whether the answer names the unit of `p` at all: a quantity whose unit word is absent is not read under the table's unit.
fn unit_named(root: &Value, quantity: &str) -> bool {
    root.pointer(&format!("/properties/meta/units/{quantity}"))
        .is_some()
}

/// Reads `body` as the compact answer for the cell `requested`.
///
/// # Errors
/// `TooLarge` (bytes, depth, steps), `Io`, `NotThisFormat` (structure), `Broken` (`updated_at`, units, a time),
/// `WrongPlace` (the echoed point is outside `requested`).
pub fn read(
    body: &mut dyn IoRead,
    limits: Limits,
    requested: &Cell,
    table: &Table,
) -> Result<Read, ReadProblem> {
    let bytes = bounded(body, limits.bytes.min(table.max_bytes))?;
    if depth_of(&bytes) > table.max_depth {
        return Err(ReadProblem::TooLarge);
    }
    let root: Value = serde_json::from_slice(&bytes).map_err(|e| {
        if e.is_syntax() || e.is_eof() {
            ReadProblem::Broken
        } else {
            ReadProblem::NotThisFormat
        }
    })?;
    if !shaped(&root) {
        return Err(ReadProblem::NotThisFormat);
    }
    if !inside(&root, requested) {
        return Err(ReadProblem::WrongPlace);
    }
    if !units_agree(&root, table) {
        return Err(ReadProblem::Broken);
    }
    let issued = root
        .pointer("/properties/meta/updated_at")
        .and_then(Value::as_str)
        .and_then(|t| Utc::parse(t).ok())
        .ok_or(ReadProblem::Broken)?;
    let steps = root
        .pointer("/properties/timeseries")
        .and_then(Value::as_array)
        .ok_or(ReadProblem::NotThisFormat)?;
    if steps.len() > table.max_steps {
        return Err(ReadProblem::TooLarge);
    }
    let mut samples = Vec::new();
    let mut dropped = 0;
    for step in steps {
        let at = step
            .get("time")
            .and_then(Value::as_str)
            .and_then(|t| Utc::parse(t).ok())
            .ok_or(ReadProblem::Broken)?;
        let readings = table
            .places()
            .iter()
            .filter(|p| unit_named(&root, p.quantity.as_str()))
            .filter_map(|p| reading_at(step, &p.part, p.quantity.as_str(), table))
            .collect();
        match Sample::new(at, readings, code_at(step, table)) {
            Ok(sample) => samples.push(sample),
            Err(_) => dropped += 1,
        }
    }
    Ok(Read {
        issued,
        samples,
        dropped,
    })
}
