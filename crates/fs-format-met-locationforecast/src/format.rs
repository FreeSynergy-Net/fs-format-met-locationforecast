//! The format object of the MET locationforecast compact answer, and its sniffer.
//!
//! Pattern: Adapter in a Registry (the `Format` trait of the interfaces: bytes in, the things to make out) + Chain of Responsibility (the
//! sniffer is one link; its answer counts only because it proves the shape from the bytes). Deviation: none.
//!
//! ONE long-lived object per format. It is pure: it says only what the BYTES say. The facts that are not in the bytes (the source entry, its
//! attribution, `expires` from the fetch, the coarsened cell) are stamped by the one generic import step (`source.fetch`), never here.
//! The media type below is OUR registry key only (RFC 6838 section 3.4, the `x.` tree): it is never sent on the wire; HTTP stays
//! `application/json`. The point of the answer is put into the reading as the check-only values `echo.lat` / `echo.lon`: the Forecast kind
//! compares them with the cell the import step fills and drops them; no stored field has that name.

use std::io::{Read, Write};

use fs_kernel_formats::{
    Candidate, CheckedName as _, Evidence, FormatSpec, KindKey, MediaType, Openness, Sample,
    Sniffer,
};
use fs_kernel_interfaces::object::{
    Format, FormatProblem, Keyed, LeftOut, Made, Node, ReadLimits, Reading, Written,
};

use crate::read::{Echo, bytes_of, parse};
use crate::{ReadProblem, Table};

/// The registry key of this format (never on the wire).
pub const MEDIA_TYPE: &str = "application/x.met.locationforecast-compact+json";
const KIND: &str = "forecasts";
const GENERAL: &str = "application/json";

fn media() -> MediaType {
    MediaType::new(MEDIA_TYPE).expect("a media type")
}

/// The MET Norway locationforecast compact JSON, read into the Forecast kind of the weather module.
#[derive(Debug)]
pub struct MetFormat {
    spec: FormatSpec,
    table: Table,
}

impl MetFormat {
    /// The format with the data shipped in this crate.
    ///
    /// # Panics
    /// Never: the names are fixed, valid ones and a test reads them.
    #[must_use]
    pub fn standard() -> Self {
        Self::with(Table::shipped())
    }

    /// The format under the given table (a settings profile replaces the ceilings).
    ///
    /// # Panics
    /// Never: the names are fixed, valid ones and a test reads them.
    #[must_use]
    pub fn with(table: Table) -> Self {
        let mut spec = FormatSpec::new(media());
        spec.sub_class_of = vec![MediaType::new(GENERAL).expect("a media type")];
        spec.reads = true;
        spec.writes = false;
        spec.shapes = vec![KindKey::parse(KIND).expect("a kind key")];
        "MET Norway locationforecast 2.0 compact (GeoJSON)".clone_into(&mut spec.standard);
        spec.open = Openness::Specification;
        "documented by MET Norway, data under CC BY 4.0".clone_into(&mut spec.open_reason);
        spec.loses = [
            "the quantities the table does not name",
            "the readings of next_6_hours and next_12_hours (only their symbol is taken as the code)",
            "the point of the answer (checked, never stored)",
        ]
        .map(str::to_owned)
        .to_vec();
        Self { spec, table }
    }
}

impl Keyed for MetFormat {
    fn key(&self) -> &str {
        MEDIA_TYPE
    }
}

fn problem(e: ReadProblem) -> FormatProblem {
    match e {
        ReadProblem::NotThisFormat => FormatProblem::NotThisFormat,
        ReadProblem::TooLarge => FormatProblem::TooLarge,
        ReadProblem::Io => FormatProblem::Io("the reader failed".into()),
        ReadProblem::Broken | ReadProblem::WrongPlace => FormatProblem::Broken(e.code().into()),
    }
}

/// An instant as RFC 3339 text (the edge of the reading: the sheet field is a dateTime).
fn when(at: fs_kernel_types::Utc) -> Result<String, FormatProblem> {
    at.to_rfc3339()
        .ok_or_else(|| FormatProblem::Broken("a time that has no text form".into()))
}

/// The UCUM code of a unit as the sheet spells it (`Cel`, not `ucum:Cel`).
fn ucum(canonical: &str) -> String {
    canonical
        .strip_prefix("ucum:")
        .unwrap_or(canonical)
        .to_owned()
}

fn echo_values(made: Made, echo: Echo) -> Made {
    made.with("echo.lat", &echo.lat.to_string())
        .with("echo.lon", &echo.lon.to_string())
}

impl Format for MetFormat {
    fn spec(&self) -> &FormatSpec {
        &self.spec
    }

    fn read(
        &self,
        bytes: &mut dyn Read,
        into: &KindKey,
        limits: ReadLimits,
    ) -> Result<Reading, FormatProblem> {
        if !self.spec.shapes.contains(into) {
            return Err(FormatProblem::NotOffered);
        }
        let raw = bytes_of(bytes, limits.bytes, &self.table).map_err(problem)?;
        let (read, echo) = parse(&raw, &self.table).map_err(problem)?;
        // The count is bounded BEFORE any Made exists: the host's bound on things made covers the time steps.
        if read.samples.len() > limits.made {
            return Err(FormatProblem::TooLarge);
        }
        let mut made = echo_values(Made::record(0), echo).with("issued", &when(read.issued)?);
        for (i, sample) in read.samples.iter().enumerate() {
            made = made.with(&format!("samples[{i}].at"), &when(sample.at())?);
            if let Some(code) = sample.code() {
                made = made.with(&format!("samples[{i}].code"), &code.wmo().to_string());
            }
            for (j, reading) in sample.readings().iter().enumerate() {
                let base = format!("samples[{i}].readings[{j}]");
                made = made
                    .with(&format!("{base}.quantity"), reading.quantity().as_str())
                    .with(
                        &format!("{base}.value"),
                        &reading.measure().value.to_string(),
                    )
                    .with(
                        &format!("{base}.unit"),
                        &ucum(&reading.measure().unit.to_string()),
                    );
            }
        }
        let mut reading = Reading::default();
        reading.made = vec![made];
        if read.dropped > 0 {
            reading.left_out = vec![LeftOut::new(
                "time steps",
                &format!("{} step(s) had no reading and no code", read.dropped),
            )];
        }
        Ok(reading)
    }

    fn write(&self, _tree: &Node, _out: &mut dyn Write) -> Result<Written, FormatProblem> {
        Err(FormatProblem::NotOffered)
    }
}

/// The sniffer of the format: it answers only when the head of the bytes shows the structure of MET's compact answer
/// (`"type":"Feature"`, a `Point` geometry, `meta`, `timeseries`), so the answer is Content evidence and counts.
#[derive(Clone, Copy, Debug, Default)]
pub struct MetSniffer;

impl Keyed for MetSniffer {
    fn key(&self) -> &'static str {
        "met.locationforecast.sniffer"
    }
}

fn mentions(head: &[u8], word: &str) -> bool {
    head.windows(word.len()).any(|w| w == word.as_bytes())
}

impl Sniffer for MetSniffer {
    fn sniff(&self, sample: &Sample<'_>) -> Vec<Candidate> {
        let head = sample.head();
        let shaped = [
            "\"Feature\"",
            "\"Point\"",
            "\"meta\"",
            "\"units\"",
            "\"timeseries\"",
        ]
        .iter()
        .all(|w| mentions(head, w));
        if shaped {
            vec![Candidate::new(media(), Evidence::Content, self.key())]
        } else {
            Vec::new()
        }
    }
}
