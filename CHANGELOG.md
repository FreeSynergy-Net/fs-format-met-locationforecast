# Changelog

Version = tag.

## Unreleased

## 0.0.1

Working version, only lightly tested, may change.

- The capped reader of the MET Norway locationforecast compact answer (`met.locationforecast.compact`, media type `application/json`): structure check, ceilings (the minimum of the host's limits and the data file's), unit words checked against the table, the echoed point compared with the requested cell and dropped, unknown symbol gives no code.
- The format data `data/met.toml` (quantities, symbol table, ceilings); the recorded Berlin answer and 15 rows.
- No `Format` trait implementation yet: it follows with the Forecast kind of the weather module.
