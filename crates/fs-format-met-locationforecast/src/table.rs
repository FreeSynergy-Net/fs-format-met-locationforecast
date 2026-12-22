//! The table of the format, read once from its data file.
//!
//! Pattern: Registry loaded from data (quantities, where they sit in the answer, units, symbol codes and the reader's ceilings are data of
//! `data/met.toml`, never literals of the code). Fails closed: a table that does not read is no format.

use std::collections::BTreeMap;

use fs_kernel_types::UnitRef;
use fs_kernel_types::contract_name::CheckedName as _;
use fs_kernel_weather_source::{Vocabulary, WeatherCode, WeatherQuantity};
use serde::Deserialize;

/// The ceilings no data file may pass (code floor of the format): 8 MiB, 10 000 steps, depth 64, symbol 256 bytes, 7 days.
const BYTES_CEILING: u64 = 8 << 20;
const STEPS_CEILING: usize = 10_000;
const DEPTH_CEILING: usize = 64;
const SYMBOL_CEILING: usize = 256;
const GOOD_HOURS_CEILING: u32 = 24 * 7;

const SHIPPED: &str = include_str!("../data/met.toml");

#[derive(Deserialize)]
struct Raw {
    format: RawFormat,
    quantity: Vec<RawQuantity>,
    symbols: BTreeMap<String, u8>,
}

#[derive(Deserialize)]
#[allow(clippy::struct_field_names)] // the names are the keys of the data file
struct RawFormat {
    max_bytes: u64,
    max_steps: usize,
    max_depth: usize,
    max_symbol_len: usize,
    max_good_hours: u32,
}

#[derive(Deserialize)]
struct RawQuantity {
    name: String,
    unit: String,
    answer_unit: String,
    part: String,
}

/// One quantity: its name, and in which part of a time step of the answer it sits (`instant`, `next_1_hours`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub quantity: WeatherQuantity,
    pub answer_unit: String,
    pub part: String,
}

/// Pattern: Registry - the vocabulary, where each quantity sits, the symbol codes and the ceilings of the reader.
#[derive(Clone, Debug)]
pub struct Table {
    pub(crate) max_bytes: u64,
    pub(crate) max_steps: usize,
    pub(crate) max_depth: usize,
    pub(crate) max_symbol_len: usize,
    max_good_hours: u32,
    vocabulary: Vocabulary,
    places: Vec<Place>,
    symbols: BTreeMap<String, WeatherCode>,
}

impl Table {
    /// The table shipped with this crate.
    ///
    /// # Panics
    /// Only if the shipped data file is broken, which a test holds.
    #[must_use]
    pub fn shipped() -> Self {
        Self::from_text(SHIPPED).expect("the shipped data file of the MET format reads")
    }

    /// The table of `text` (a data file as `data/met.toml`); a ceiling above the code floor is clamped to it.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let raw: Raw = toml::from_str(text).ok()?;
        let mut vocabulary = Vocabulary::new();
        let mut places = Vec::new();
        for q in &raw.quantity {
            let quantity = WeatherQuantity::parse(&q.name).ok()?;
            // A quantity listed twice is an unclear table: refused, never merged.
            if places.iter().any(|p: &Place| p.quantity == quantity) {
                return None;
            }
            vocabulary = vocabulary.with(quantity.clone(), UnitRef::ucum(&q.unit).ok()?);
            places.push(Place {
                quantity,
                answer_unit: q.answer_unit.clone(),
                part: q.part.clone(),
            });
        }
        let symbols = raw
            .symbols
            .iter()
            .map(|(name, code)| Some((name.clone(), WeatherCode::from_wmo(*code).ok()?)))
            .collect::<Option<_>>()?;
        let f = raw.format;
        Some(Self {
            max_bytes: f.max_bytes.clamp(1, BYTES_CEILING),
            max_steps: f.max_steps.clamp(1, STEPS_CEILING),
            max_depth: f.max_depth.clamp(1, DEPTH_CEILING),
            max_symbol_len: f.max_symbol_len.clamp(1, SYMBOL_CEILING),
            max_good_hours: f.max_good_hours.clamp(1, GOOD_HOURS_CEILING),
            vocabulary,
            places,
            symbols,
        })
    }

    /// The most hours a forecast may be good for after it was issued (the receiving end clamps `expires` with it).
    #[must_use]
    pub fn max_good_hours(&self) -> u32 {
        self.max_good_hours
    }

    /// The quantities the format delivers.
    #[must_use]
    pub fn vocabulary(&self) -> &Vocabulary {
        &self.vocabulary
    }

    pub(crate) fn places(&self) -> &[Place] {
        &self.places
    }

    /// The code of a MET symbol such as `partlycloudy_night` (the day-part suffix is dropped); `None` for an unknown symbol or one longer than the ceiling.
    #[must_use]
    pub fn code_of(&self, symbol: &str) -> Option<WeatherCode> {
        if symbol.len() > self.max_symbol_len {
            return None;
        }
        let base = symbol
            .strip_suffix("_day")
            .or_else(|| symbol.strip_suffix("_night"))
            .or_else(|| symbol.strip_suffix("_polartwilight"))
            .unwrap_or(symbol);
        self.symbols.get(base).copied()
    }
}
