# Checklist: fs-format-met-locationforecast

What is left to complete this repo.

- [ ] 22.12. First slice (c10, local branch c10/first-slice, not pushed): the pure capped reader (structure check, ceilings = min(host, data), unit check, point-inside-cell check), the format data `data/met.toml`, the recorded Berlin answer, 12 rows. Needs both advisors' rows on the code (untrusted input), then one push, the `fs-release` run through the preapproved entry (c7), and the pins (0.8.0) once 0.8.1 of the weather-source crate is indexed.
- [ ] The `Format` trait impl (`spec()` for `met.locationforecast.compact`, media type `application/json`, `read` into `Made` for the hosted `Forecast` kind: one import = one write unit, `expires` from Fetched passed in by `source.fetch`, `issued` clamped by the receiving end) and `run_format` of the conformance kit. Waits for the `Forecast` kind sheet in fs-module-weather (NOTE-weather-kind.md §1).
- [ ] The source entry (endpoint, hosts, caps, licence, credit) is a record of the ONE connections module, shipped as its catalog data package (R5.1/R5.4/R5.5 step 3); the draft is ideas/DATA-met-source-entry-draft.toml (shape per SourceSheet: provides = ["weather.forecast"], hosts, size_cap, time_cap, expires_min, format, licence; credit as a text-object name). Not here, not in fs-module-weather.
- [ ] Our own symbol table (`data/met.toml`) is approximate: MET symbols are mapped to numbers of the WMO present-weather range; refine with the weather module (the WMO table text is not shipped, no open licence).
