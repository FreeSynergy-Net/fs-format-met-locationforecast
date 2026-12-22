//! Why a body was not read.
//!
//! Pattern: Result Object (a closed set of reasons, each with a stable code).

/// Why the reader gave nothing. Never carries a piece of the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReadProblem {
    /// The bytes are not the compact answer of MET (the structure check failed).
    NotThisFormat,
    /// The bytes have the shape but a needed part is missing or wrong (`updated_at`, a time, a number).
    Broken,
    /// A ceiling was reached: bytes, time steps, nesting depth or symbol length.
    TooLarge,
    /// The point the answer echoes lies outside the requested cell: a wrong answer.
    WrongPlace,
    /// The reader failed.
    Io,
}

impl ReadProblem {
    /// The code for messages and reports.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NotThisFormat => "not-this-format",
            Self::Broken => "broken",
            Self::TooLarge => "too-large",
            Self::WrongPlace => "wrong-place",
            Self::Io => "io",
        }
    }
}
