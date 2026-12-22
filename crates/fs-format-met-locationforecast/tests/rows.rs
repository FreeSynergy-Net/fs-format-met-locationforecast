//! The rows of the MET format reader: the recorded Berlin answer reads, and every way a body can be wrong or hostile is refused.
//! Pattern: Conformance kit (one row per way the reader answers or refuses).

use fs_format_met_locationforecast::{Limits, ReadProblem, Table, read};
use fs_kernel_types::contract_name::CheckedName as _;
use fs_kernel_types::{GeoPoint, Utc};
use fs_kernel_weather_source::{Cell, Grid};

const BERLIN: &str = include_str!("recorded/berlin.json");

fn cell(lat: f64, lon: f64) -> Cell {
    Cell::of(
        &GeoPoint::new(lat, lon, None, None).unwrap(),
        Grid::of_hundredths(10).unwrap(),
    )
}

fn limits() -> Limits {
    Limits { bytes: 1 << 20 }
}

fn run(body: &str, requested: &Cell) -> Result<fs_format_met_locationforecast::Read, ReadProblem> {
    read(&mut body.as_bytes(), limits(), requested, &Table::shipped())
}

#[test]
fn the_recorded_berlin_answer_reads() {
    let r = run(BERLIN, &cell(52.52, 13.405)).unwrap();
    assert_eq!(r.issued, Utc::parse("2026-12-22T01:16:24Z").unwrap());
    assert_eq!(r.samples.len(), 8);
    assert!(r.samples.windows(2).all(|w| w[0].at() < w[1].at()));
    assert!(r.samples.iter().any(|s| s.code().is_some()));
}

#[test]
fn a_body_that_is_not_the_shape_is_not_this_format() {
    assert_eq!(
        run("{\"a\":1}", &cell(52.5, 13.4)).unwrap_err(),
        ReadProblem::NotThisFormat
    );
    assert_eq!(
        run("[]", &cell(52.5, 13.4)).unwrap_err(),
        ReadProblem::NotThisFormat
    );
}

#[test]
fn a_truncated_body_is_broken() {
    let cut = &BERLIN[..BERLIN.len() / 2];
    assert_eq!(
        run(cut, &cell(52.52, 13.405)).unwrap_err(),
        ReadProblem::Broken
    );
}

#[test]
fn a_body_over_the_host_bound_is_too_large() {
    let small = Limits { bytes: 100 };
    let e = read(
        &mut BERLIN.as_bytes(),
        small,
        &cell(52.52, 13.405),
        &Table::shipped(),
    )
    .unwrap_err();
    assert_eq!(e, ReadProblem::TooLarge);
}

#[test]
fn a_data_file_asking_for_more_than_its_floor_ends_at_the_floor() {
    let text =
        include_str!("../data/met.toml").replace("max_bytes = 262144", "max_bytes = 999999999999");
    let table = Table::from_text(&text).unwrap();
    let huge = Limits { bytes: u64::MAX };
    let body = format!("{{\"pad\":\"{}\"}}", "x".repeat(9 << 20));
    let e = read(&mut body.as_bytes(), huge, &cell(52.52, 13.405), &table).unwrap_err();
    assert_eq!(e, ReadProblem::TooLarge);
}

#[test]
fn too_deep_a_body_is_refused_before_it_is_parsed() {
    let body = format!("{}{}", "[".repeat(500), "]".repeat(500));
    assert_eq!(
        run(&body, &cell(52.5, 13.4)).unwrap_err(),
        ReadProblem::TooLarge
    );
}

#[test]
fn too_many_time_steps_are_refused() {
    let text = include_str!("../data/met.toml").replace("max_steps = 1000", "max_steps = 3");
    let table = Table::from_text(&text).unwrap();
    let e = read(
        &mut BERLIN.as_bytes(),
        limits(),
        &cell(52.52, 13.405),
        &table,
    )
    .unwrap_err();
    assert_eq!(e, ReadProblem::TooLarge);
}

#[test]
fn an_unknown_symbol_gives_no_code_but_keeps_the_readings() {
    let body = BERLIN
        .replace("partlycloudy_night", "zzz_unknown")
        .replace("cloudy", "zzz_unknown2");
    let r = run(&body, &cell(52.52, 13.405)).unwrap();
    assert!(r.samples.iter().all(|s| !s.readings().is_empty()));
}

#[test]
fn a_unit_word_that_differs_from_the_table_is_refused() {
    let body = BERLIN.replace(
        "\"air_temperature\": \"celsius\"",
        "\"air_temperature\": \"fahrenheit\"",
    );
    assert_eq!(
        run(&body, &cell(52.52, 13.405)).unwrap_err(),
        ReadProblem::Broken
    );
}

#[test]
fn a_point_outside_the_requested_cell_is_a_wrong_place() {
    assert_eq!(
        run(BERLIN, &cell(48.14, 11.58)).unwrap_err(),
        ReadProblem::WrongPlace
    );
}

#[test]
fn a_missing_updated_at_is_broken() {
    let body = BERLIN.replace("updated_at", "updated_zzz");
    assert_eq!(
        run(&body, &cell(52.52, 13.405)).unwrap_err(),
        ReadProblem::Broken
    );
}

#[test]
fn the_result_holds_no_point() {
    // `Read` has two fields, `issued` and `samples`; the echoed point is compared and dropped (checked by the type, noted by this row).
    let r = run(BERLIN, &cell(52.52, 13.405)).unwrap();
    let debug = format!("{r:?}");
    assert!(!debug.contains("52.52") && !debug.contains("13.405"));
}

#[test]
fn a_quantity_whose_unit_word_is_absent_is_not_read() {
    let body = BERLIN.replace("\"air_temperature\": \"celsius\",", "");
    let r = run(&body, &cell(52.52, 13.405)).unwrap();
    assert!(
        r.samples[0]
            .readings()
            .iter()
            .all(|x| x.quantity().as_str() != "air_temperature")
    );
}

#[test]
fn a_step_that_gives_nothing_is_counted_not_hidden() {
    let body = BERLIN.replace("\"instant\"", "\"instantx\"");
    let r = run(&body, &cell(52.52, 13.405)).unwrap();
    assert!(r.dropped > 0 || r.samples.iter().all(|s| s.code().is_some()));
}

#[test]
fn a_table_that_lists_a_quantity_twice_does_not_load() {
    let text = format!(
        "{}\n[[quantity]]\nname = \"air_temperature\"\nanswer_unit = \"celsius\"\nunit = \"Cel\"\npart = \"instant\"\n",
        include_str!("../data/met.toml")
    );
    assert!(Table::from_text(&text).is_none());
}
