# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-24

### Added

- The 5 Quilt opcodes as typed, serde-derived structs: `Bind`, `Link`,
  `Effect`, `View`, `Tick`.
- `CellGraph`: a serializable collection of the five opcodes with
  chainable `&mut Self` builders (`bind`, `bind_with`, `link`,
  `link_unit`, `effect`, `view`, `tick`, `tick_at`).
- JSON round-trip (`to_json` / `from_json`) with a snake_case wire shape
  byte-compatible with the reference Python implementation.
- Query API: `reachable` (transitive closure, optional relation filter,
  `BTreeSet<String>` result), `dependents_of`, `has_cycle` (iterative
  three-color DFS returning the cycle path), and `stats` (typed
  `GraphStats`).
- `gold_demo()` — the 8 polyformalisms in one typed cell-graph.
- Deterministic-by-default serialization: timestamps are explicit fields
  defaulting to `0.0`.
