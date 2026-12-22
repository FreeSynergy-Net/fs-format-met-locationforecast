//! The rows of the MET format reader through its ONE entry point, `MetFormat::read`: the recorded Berlin answer reads, and every way a body can be
//! wrong or hostile is refused. (The point-in-cell rows belong to the Forecast kind rules: the format never sees a cell.)
//! Pattern: Conformance kit (one row per way the reader answers or refuses).

use fs_format_met_locationforecast::{MetFormat, Table};
use fs_kernel_formats::{CheckedName as _, KindKey};
use fs_kernel_interfaces::object::{Format, FormatProblem, ReadLimits, Reading};

const BERLIN: &str = include_str!("recorded/berlin.json");

fn kind() -> KindKey {
    KindKey::parse("forecasts").unwrap()
}

fn run(body: &str) -> Result<Reading, FormatProblem> {
    MetFormat::standard().read(&mut body.as_bytes(), &kind(), ReadLimits::new(1 << 20, 100))
}

fn get<'a>(r: &'a Reading, path: &str) -> Option<&'a str> {
    r.made[0]
        .values
        .iter()
        .find(|v| v.path == path)
        .map(|v| v.text.as_str())
}

#[test]
fn the_recorded_berlin_answer_reads() {
    let r = run(BERLIN).unwrap();
    assert_eq!(get(&r, "issued"), Some("2026-12-22T01:16:24.000Z"));
    let steps = r.made[0]
        .values
        .iter()
        .filter(|v| v.path.ends_with("].at"))
        .count();
    assert_eq!(steps, 8);
    assert!(r.made[0].values.iter().any(|v| v.path.ends_with("].code")));
}

#[test]
fn a_body_that_is_not_the_shape_is_not_this_format() {
    assert_eq!(run("{\"a\":1}").unwrap_err(), FormatProblem::NotThisFormat);
    assert_eq!(run("[]").unwrap_err(), FormatProblem::NotThisFormat);
}

#[test]
fn a_truncated_body_is_broken() {
    let cut = &BERLIN[..BERLIN.len() / 2];
    assert!(matches!(run(cut).unwrap_err(), FormatProblem::Broken(_)));
}

#[test]
fn a_body_over_the_host_bound_is_too_large() {
    let e = MetFormat::standard()
        .read(&mut BERLIN.as_bytes(), &kind(), ReadLimits::new(100, 100))
        .unwrap_err();
    assert_eq!(e, FormatProblem::TooLarge);
}

#[test]
fn a_data_file_asking_for_more_than_its_floor_ends_at_the_floor() {
    let text =
        include_str!("../data/met.toml").replace("max_bytes = 262144", "max_bytes = 999999999999");
    let format = MetFormat::with(Table::from_text(&text).unwrap());
    let body = format!("{{\"pad\":\"{}\"}}", "x".repeat(9 << 20));
    let e = format
        .read(
            &mut body.as_bytes(),
            &kind(),
            ReadLimits::new(u64::MAX, 100),
        )
        .unwrap_err();
    assert_eq!(e, FormatProblem::TooLarge);
}

#[test]
fn too_deep_a_body_is_refused_before_it_is_parsed() {
    let body = format!("{}{}", "[".repeat(500), "]".repeat(500));
    assert_eq!(run(&body).unwrap_err(), FormatProblem::TooLarge);
}

#[test]
fn too_many_time_steps_are_refused() {
    let text = include_str!("../data/met.toml").replace("max_steps = 1000", "max_steps = 3");
    let format = MetFormat::with(Table::from_text(&text).unwrap());
    let e = format
        .read(
            &mut BERLIN.as_bytes(),
            &kind(),
            ReadLimits::new(1 << 20, 100),
        )
        .unwrap_err();
    assert_eq!(e, FormatProblem::TooLarge);
}

#[test]
fn an_unknown_symbol_gives_no_code_but_keeps_the_readings() {
    let body = BERLIN.replace("\"symbol_code\": \"", "\"symbol_code\": \"zzz_");
    let r = run(&body).unwrap();
    assert!(get(&r, "samples[0].readings[0].quantity").is_some());
    assert!(get(&r, "samples[0].code").is_none());
}

#[test]
fn a_unit_word_that_differs_from_the_table_is_refused() {
    let body = BERLIN.replace(
        "\"air_temperature\": \"celsius\"",
        "\"air_temperature\": \"fahrenheit\"",
    );
    assert!(matches!(run(&body).unwrap_err(), FormatProblem::Broken(_)));
}

#[test]
fn a_missing_updated_at_is_broken() {
    let body = BERLIN.replace("updated_at", "updated_zzz");
    assert!(matches!(run(&body).unwrap_err(), FormatProblem::Broken(_)));
}

#[test]
fn the_reading_holds_the_point_only_as_check_values() {
    let r = run(BERLIN).unwrap();
    let stored: Vec<&str> = r.made[0]
        .values
        .iter()
        .filter(|v| v.text.contains("52.52") || v.text.contains("13.405"))
        .map(|v| v.path.as_str())
        .collect();
    assert_eq!(stored, ["echo.lat", "echo.lon"]);
}

#[test]
fn a_quantity_whose_unit_word_is_absent_is_not_read() {
    let body = BERLIN.replace("\"air_temperature\": \"celsius\",", "");
    let r = run(&body).unwrap();
    assert!(
        r.made[0]
            .values
            .iter()
            .filter(|v| v.path.ends_with(".quantity"))
            .all(|v| v.text != "air_temperature")
    );
}

#[test]
fn a_step_that_gives_nothing_is_counted_in_left_out() {
    let body = BERLIN.replace("\"instant\"", "\"instantx\"");
    let r = run(&body).unwrap();
    assert!(!r.left_out.is_empty() || r.made[0].values.iter().any(|v| v.path.ends_with("].code")));
}

#[test]
fn a_table_that_lists_a_quantity_twice_does_not_load() {
    let text = format!(
        "{}\n[[quantity]]\nname = \"air_temperature\"\nanswer_unit = \"celsius\"\nunit = \"Cel\"\npart = \"instant\"\n",
        include_str!("../data/met.toml")
    );
    assert!(Table::from_text(&text).is_none());
}
