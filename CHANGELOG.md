# Changelog

Version = tag.

## Unreleased

- The format object `MetFormat` (the released `Format` trait; key = the registry media type `application/x.met.locationforecast-compact+json`, sub-class of `application/json`, reads only) and its sniffer `MetSniffer` (counts only when the bytes show the structure). One `Made` forecast with the samples as owned parts (`samples[i].readings[j].…`); the echoed point only as the check-only values `echo.lat` / `echo.lon`; nothing from outside the bytes (source, licence, credit, `expires`, the cell) is in it. The only entry point is `MetFormat::read` (the old free `read` that decided the cell is gone: the cell rows belong to the kind rules); `when()` refuses a time with no text form.

## 0.0.1

Working version, only lightly tested, may change.

- The capped reader of the MET Norway locationforecast compact answer (`met.locationforecast.compact`, media type `application/json`): structure check, ceilings (the minimum of the host's limits and the data file's), unit words checked against the table, the echoed point compared with the requested cell and dropped, unknown symbol gives no code.
- The format data `data/met.toml` (quantities, symbol table, ceilings); the recorded Berlin answer and 15 rows.
- No `Format` trait implementation yet: it follows with the Forecast kind of the weather module.
