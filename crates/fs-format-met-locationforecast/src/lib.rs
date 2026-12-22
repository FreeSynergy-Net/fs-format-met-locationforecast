//! The format package of the MET Norway locationforecast compact JSON (`met.locationforecast.compact`).
//!
//! Pattern: Adapter (bytes of one format in, the shape of the weather-source standard out). It reads bytes and nothing else: no request,
//! no network, no clock, no store. The facts of the source (endpoint, hosts, caps, licence, credit) are the source entry, not this crate.

mod bounds;
mod format;
mod problem;
mod read;
mod table;

pub use format::{MEDIA_TYPE, MetFormat, MetSniffer};
pub use problem::ReadProblem;
pub use table::Table;
