//! The rows of the format object and its sniffer: the recorded Berlin answer becomes ONE `Made` forecast with its samples as owned parts,
//! the echoed point is a check-only value, nothing from outside the bytes is in it, and the sniffer counts only when the bytes prove the shape.
//! Pattern: Conformance kit (one row per way the object answers or refuses).

use fs_format_met_locationforecast::{MEDIA_TYPE, MetFormat, MetSniffer};
use fs_kernel_formats::{CheckedName as _, Evidence, KindKey, Sample, Sniffer};
use fs_kernel_interfaces::object::{Format, FormatProblem, Keyed, ReadLimits};

const BERLIN: &str = include_str!("recorded/berlin.json");

fn kind() -> KindKey {
    KindKey::parse("forecasts").unwrap()
}

fn limits() -> ReadLimits {
    ReadLimits::new(1 << 20, 100)
}

#[test]
fn the_key_and_the_declaration_are_the_registry_key_and_json_is_its_parent() {
    let f = MetFormat::standard();
    assert_eq!(f.key(), MEDIA_TYPE);
    assert!(MEDIA_TYPE.starts_with("application/x."));
    assert!(f.spec().reads && !f.spec().writes);
    assert_eq!(f.spec().sub_class_of.len(), 1);
    assert_eq!(f.spec().shapes, vec![kind()]);
}

#[test]
fn the_recorded_answer_is_one_made_forecast_with_owned_samples() {
    let r = MetFormat::standard()
        .read(&mut BERLIN.as_bytes(), &kind(), limits())
        .unwrap();
    assert_eq!(r.made.len(), 1);
    let m = &r.made[0];
    assert_eq!((m.place, m.word.as_str(), m.onto), (0, "create", None));
    let get = |p: &str| {
        m.values
            .iter()
            .find(|v| v.path == p)
            .map(|v| v.text.as_str())
    };
    assert_eq!(get("issued"), Some("2026-12-22T01:16:24.000Z"));
    assert!(get("samples[0].at").is_some() && get("samples[7].at").is_some());
    assert_eq!(
        get("samples[0].readings[0].quantity"),
        Some("air_temperature")
    );
    assert_eq!(get("samples[0].readings[0].unit"), Some("Cel"));
    assert!(get("samples[0].code").is_some());
}

#[test]
fn nothing_outside_the_bytes_is_in_the_reading() {
    let r = MetFormat::standard()
        .read(&mut BERLIN.as_bytes(), &kind(), limits())
        .unwrap();
    for v in &r.made[0].values {
        for banned in [
            "source",
            "derivedFrom",
            "license",
            "credit",
            "expires",
            "grid",
            "south",
            "west",
        ] {
            assert_ne!(
                v.path, banned,
                "{banned} is stamped by the import step, not read"
            );
        }
    }
}

#[test]
fn the_echoed_point_is_only_a_check_value() {
    let r = MetFormat::standard()
        .read(&mut BERLIN.as_bytes(), &kind(), limits())
        .unwrap();
    let paths: Vec<&str> = r.made[0].values.iter().map(|v| v.path.as_str()).collect();
    assert!(paths.contains(&"echo.lat") && paths.contains(&"echo.lon"));
}

#[test]
fn another_kind_is_not_offered() {
    let other = KindKey::parse("drawing").unwrap();
    let e = MetFormat::standard()
        .read(&mut BERLIN.as_bytes(), &other, limits())
        .unwrap_err();
    assert_eq!(e, FormatProblem::NotOffered);
}

#[test]
fn more_time_steps_than_the_host_bound_is_too_large_before_anything_is_made() {
    let e = MetFormat::standard()
        .read(&mut BERLIN.as_bytes(), &kind(), ReadLimits::new(1 << 20, 3))
        .unwrap_err();
    assert_eq!(e, FormatProblem::TooLarge);
}

#[test]
fn a_foreign_body_is_not_this_format() {
    let e = MetFormat::standard()
        .read(&mut "{\"a\":1}".as_bytes(), &kind(), limits())
        .unwrap_err();
    assert_eq!(e, FormatProblem::NotThisFormat);
}

#[test]
fn the_sniffer_counts_only_when_the_bytes_prove_the_shape() {
    let yes = MetSniffer.sniff(&Sample::new(BERLIN.as_bytes()));
    assert_eq!(yes.len(), 1);
    assert_eq!(yes[0].evidence, Evidence::Content);
    assert_eq!(yes[0].media_type.as_str(), MEDIA_TYPE);
    assert_eq!(MetSniffer.sniff(&Sample::new(b"{\"a\":1}")), vec![]);
    assert_eq!(MetSniffer.sniff(&Sample::new(b"")), vec![]);
    // a claim alone never makes it: a body that only says "application/json" gets no answer from this sniffer
    assert_eq!(MetSniffer.sniff(&Sample::new(b"[1,2,3]")), vec![]);
}
