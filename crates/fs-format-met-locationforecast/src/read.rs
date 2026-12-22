//! Reading the compact answer into samples.
//!
//! Pattern: Tolerant Reader behind a strict gate (the structure check and every ceiling come first; then only the parts the table names are
//! looked at, an unknown part is ignored) + Adapter (bytes in, value objects out). Pure: no clock, no network, no store. The point the answer
//! echoes is handed on only as a check value (the Forecast kind compares it with the cell and drops it); it is never part of the result.

use std::io::Read as IoRead;

use fs_kernel_types::contract_name::CheckedName as _;
use fs_kernel_types::{Decimal, Measure, Utc};
use fs_kernel_weather_source::{Reading, Sample, WeatherCode};
use serde_json::Value;

use crate::bounds::{bounded, depth_of};
use crate::{ReadProblem, Table};

/// What the reader gives: the instant the data was made and the samples in time order. No point, no cell.
#[derive(Debug)]
pub(crate) struct Read {
    /// `properties.meta.updated_at`; the receiving end clamps a future one to now.
    pub issued: Utc,
    /// The samples in the order of the answer (strictly rising time is the check of `Forecast::new`, not of this reader).
    pub samples: Vec<Sample>,
    /// How many time steps `Sample::new` refused (no reading and no code, a quantity twice): counted so a notice can say it.
    pub dropped: usize,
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

/// The point the answer echoes (latitude, longitude). Only ever a CHECK value: it is compared and dropped, never part of a [`Read`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Echo {
    pub lat: f64,
    pub lon: f64,
}

fn echo_of(root: &Value) -> Option<Echo> {
    let c = root.pointer("/geometry/coordinates")?.as_array()?;
    Some(Echo {
        lon: c.first()?.as_f64()?,
        lat: c.get(1)?.as_f64()?,
    })
}

/// Reads `bytes` (already bounded by the caller) as the compact answer; gives the samples and the echoed point (a check value).
pub(crate) fn parse(bytes: &[u8], table: &Table) -> Result<(Read, Echo), ReadProblem> {
    if depth_of(bytes) > table.max_depth {
        return Err(ReadProblem::TooLarge);
    }
    let root: Value = serde_json::from_slice(bytes).map_err(|e| {
        if e.is_syntax() || e.is_eof() {
            ReadProblem::Broken
        } else {
            ReadProblem::NotThisFormat
        }
    })?;
    if !shaped(&root) {
        return Err(ReadProblem::NotThisFormat);
    }
    let echo = echo_of(&root).ok_or(ReadProblem::Broken)?;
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
    Ok((
        Read {
            issued,
            samples,
            dropped,
        },
        echo,
    ))
}

/// Reads at most `limit` bytes of `body` (the minimum of the host's limit and the table's ceiling).
pub(crate) fn bytes_of(
    body: &mut dyn IoRead,
    limit: u64,
    table: &Table,
) -> Result<Vec<u8>, ReadProblem> {
    bounded(body, limit.min(table.max_bytes))
}
