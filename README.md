# quilt-types

The **DECLARATION layer** of the Quilt polyformalism: the 5 opcodes as
typed, JSON-serializable, queryable cell-graphs.

Quilt is a small set of primitives that recurs across many systems —
spreadsheets, MUDs, reactive UI, pub/sub buses, TTRPG state. The same 5
opcodes exist at two layers:

| Layer       | Crate           | Role                                            |
|-------------|-----------------|-------------------------------------------------|
| RUNTIME     | [`quilt-core`]  | Living cells: `Cell`/`Fabric` traits, evaluation  |
| DECLARATION | `quilt-types`   | This crate: static, serializable, queryable     |

In compiler terms: `quilt-types` is the **AST**, `quilt-core` is the **VM**.
A `CellGraph` built here can be serialized, shipped, stored, and diffed —
and only then executed by a runtime. Nothing in this crate ever evaluates.

[`quilt-core`]: https://github.com/SuperInstance/quilt-core-rust

## The 5 opcodes

- `Bind` — make a thing: `name`, `value`, `immutable`
- `Link` — connect things with a typed, weighted relation: `a`, `b`, `relation`, `weight`
- `Effect` — a reversible transformation: `target`, `forward_name`, `inverse_name`, `arg`
- `View` — project a target for a viewer: `target`, `viewer`, `projection`
- `Tick` — advance time: `dt`, `at`

## Example

```rust
use quilt_types::CellGraph;
use serde_json::json;

let mut g = CellGraph::new();
g.bind("A1", json!(10))
    .bind("A2", json!(20))
    .bind("B1", json!(0))
    .link("B1", "A1", "depends_on", 1.0)
    .link("B1", "A2", "depends_on", 1.0)
    .tick(1.0);

assert_eq!(g.reachable("B1", Some("depends_on")).len(), 3);
assert_eq!(g.dependents_of("A1"), ["B1".to_string()].into_iter().collect());
assert!(g.has_cycle("depends_on").is_none());

let text = g.to_json()?;
let g2 = CellGraph::from_json(&text)?;
assert_eq!(g2, g);
# Ok::<(), serde_json::Error>(())
```

## Query API

- `reachable(start, relation)` — transitive closure from a cell, optionally
  relation-filtered; returns `BTreeSet<String>` (empty if `start` is unbound)
- `dependents_of(target)` — every cell that links *into* `target`
- `has_cycle(relation)` — iterative three-color DFS; returns the cycle
  path or `None`
- `stats()` — population counts as the typed `GraphStats` struct

## Serialization

`CellGraph` and all five opcodes derive `serde::{Serialize, Deserialize}`.
The wire shape is snake_case JSON
`{"binds": [...], "links": [...], "effects": [...], "views": [...], "ticks": [...]}`,
byte-compatible with the reference Python implementation's `to_json()` /
`from_json()`. Timestamps default to `0.0` so serialization stays
deterministic — inject wall-clock time explicitly if you want it.

Saving a NaN or infinite number is an error, because JSON cannot hold one.

## The gold demo

`gold_demo()` builds the reference graph of the polyformalism: a quilt
cell, a Cordis plugin, a spreadsheet, a MUD room, a TTRPG stat block, a
boat in a bay, a model weight, and a pub/sub bus — all expressed with
nothing but the 5 opcodes, plus effects, views, and one tick.

## Version history

| Version | Released | What changed |
|---|---|---|
| 0.1.1 | see crates.io | Non-finite numbers are refused on save; floats load back exactly. |
| 0.1.0 | see crates.io | First release. |

## License

MIT © Casey Digennaro (SuperInstance)
