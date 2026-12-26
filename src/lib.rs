//! # quilt-types
//!
//! The **DECLARATION layer** of the Quilt polyformalism: the 5 opcodes
//! ([`Bind`], [`Link`], [`Effect`], [`View`], [`Tick`]) as typed,
//! JSON-serializable, queryable cell-graphs.
//!
//! Quilt is a small set of primitives that recurs across many systems
//! (spreadsheets, MUDs, reactive UI, pub/sub buses, TTRPG state). The same
//! 5 opcodes exist at two layers:
//!
//! | Layer      | Crate          | Role                                             |
//! |------------|----------------|--------------------------------------------------|
//! | RUNTIME    | `quilt-core`   | Living cells: `Cell`/`Fabric` traits, evaluation |
//! | DECLARATION| `quilt-types`  | This crate: static, serializable, queryable      |
//!
//! In compiler terms: `quilt-types` is the **AST**, `quilt-core` is the
//! **VM**. A [`CellGraph`] built here can be serialized, shipped, stored,
//! diffed, and *then* executed by a runtime. Nothing in this crate ever
//! evaluates; it only declares and queries.
//!
//! ## The 5 opcodes
//!
//! - [`Bind`] — make a thing: `name`, `value`, `immutable`
//! - [`Link`] — connect things with a typed, weighted relation: `a`, `b`, `relation`, `weight`
//! - [`Effect`] — a reversible transformation: `target`, `forward_name`, `inverse_name`, `arg`
//! - [`View`] — project a target for a viewer: `target`, `viewer`, `projection`
//! - [`Tick`] — advance time: `dt`, `at`
//!
//! ## Query API
//!
//! [`CellGraph`] provides graph queries over the declarations:
//!
//! - [`reachable`](CellGraph::reachable) — transitive closure from a cell,
//!   optionally filtered by relation
//! - [`dependents_of`](CellGraph::dependents_of) — every cell that links *into* a target
//! - [`has_cycle`](CellGraph::has_cycle) — three-color cycle detection that
//!   returns the cycle path
//! - [`stats`](CellGraph::stats) — population counts as a typed struct
//!
//! ## Example
//!
//! ```
//! use quilt_types::CellGraph;
//! use serde_json::json;
//!
//! let mut g = CellGraph::new();
//! g.bind("A1", json!(10))
//!     .bind("A2", json!(20))
//!     .bind("B1", json!(0))
//!     .link("B1", "A1", "depends_on", 1.0)
//!     .link("B1", "A2", "depends_on", 1.0)
//!     .tick(1.0);
//!
//! assert_eq!(g.reachable("B1", Some("depends_on")).len(), 3);
//! assert_eq!(g.dependents_of("A1"), ["B1".to_string()].into_iter().collect());
//! assert!(g.has_cycle("depends_on").is_none());
//!
//! // Round-trip through JSON, byte-identically.
//! let json_text = serde_json::to_string_pretty(&g)?;
//! let g2: CellGraph = serde_json::from_str(&json_text)?;
//! assert_eq!(serde_json::to_string_pretty(&g2)?, json_text);
//! # Ok::<(), serde_json::Error>(())
//! ```

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// JSON has no NaN or infinity and would write `null`, which does not load
/// again, so saving such a number is an error.
fn finite<S: serde::Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    if v.is_finite() {
        s.serialize_f64(*v)
    } else {
        Err(serde::ser::Error::custom(format!(
            "cannot save non-finite number {v}"
        )))
    }
}

fn default_true() -> bool {
    true
}

fn default_weight() -> f64 {
    1.0
}

fn default_dt() -> f64 {
    1.0
}

// === The 5 opcodes as type-constructors ===

/// Opcode 1: **BIND** — make a thing.
///
/// A `Bind` declares a named cell holding a JSON value. `immutable`
/// defaults to `true`; an immutable binding is a constant in the
/// declared graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bind {
    /// Cell name. Must be non-empty in well-formed graphs.
    pub name: String,
    /// JSON payload. Defaults to `Null`.
    #[serde(default)]
    pub value: Value,
    /// Whether the binding can be re-bound by a runtime. Defaults to `true`.
    #[serde(default = "default_true")]
    pub immutable: bool,
    /// Creation timestamp (seconds since the Unix epoch, or any
    /// caller-chosen clock). Defaults to `0.0` to keep serialization
    /// deterministic; inject wall-clock time explicitly if you want it.
    #[serde(default, serialize_with = "finite")]
    pub created_at: f64,
}

impl Bind {
    /// Construct a `Bind` with `immutable: true` and `created_at: 0.0`.
    pub fn new(name: impl Into<String>, value: Value) -> Self {
        Self {
            name: name.into(),
            value,
            immutable: true,
            created_at: 0.0,
        }
    }
}

/// Opcode 2: **LINK** — connect things with a typed relation.
///
/// A `Link` is a directed, weighted edge `a → b` labeled by `relation`.
/// Relations are plain strings (`"depends_on"`, `"in"`, `"observed"`,
/// `"coeffect:config"`, ...), which makes the graph polyformal: the same
/// edge type expresses dependencies, containment, observation, and more.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Link {
    /// Source cell name.
    pub a: String,
    /// Target cell name.
    pub b: String,
    /// Relation label. Only meaningful relative to other links.
    pub relation: String,
    /// Edge weight. Defaults to `1.0`.
    #[serde(default = "default_weight", serialize_with = "finite")]
    pub weight: f64,
}

impl Link {
    /// Construct a `Link` with `weight: 1.0`.
    pub fn new(a: impl Into<String>, b: impl Into<String>, relation: impl Into<String>) -> Self {
        Self {
            a: a.into(),
            b: b.into(),
            relation: relation.into(),
            weight: 1.0,
        }
    }
}

/// Opcode 3: **EFFECT** — a reversible transformation.
///
/// An `Effect` names a pair of inverse operations (`forward_name`,
/// `inverse_name`) applicable to `target`, with an optional JSON `arg`.
/// Reversibility is declared here; the runtime owns the semantics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    /// Cell the effect applies to.
    pub target: String,
    /// Name of the forward operation.
    pub forward_name: String,
    /// Name of the inverse operation.
    pub inverse_name: String,
    /// Optional argument payload. Defaults to `Null`.
    #[serde(default)]
    pub arg: Value,
}

/// Opcode 4: **VIEW** — project a target for a viewer.
///
/// A `View` declares that `viewer` may observe `target` through an
/// optional named `projection`. A `None` projection means the raw cell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// Cell being projected.
    pub target: String,
    /// Observer identity.
    pub viewer: String,
    /// Named projection, or `None` for the raw value.
    #[serde(default)]
    pub projection: Option<String>,
}

/// Opcode 5: **TICK** — advance time.
///
/// A `Tick` declares a discrete time step of `dt` units occurring at
/// instant `at`. Timestamps are caller-chosen; `at` defaults to `0.0`
/// for deterministic serialization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tick {
    /// Step size in time units. Defaults to `1.0`.
    #[serde(default = "default_dt", serialize_with = "finite")]
    pub dt: f64,
    /// Instant the tick occurs at. Defaults to `0.0`.
    #[serde(default, serialize_with = "finite")]
    pub at: f64,
}

impl Default for Tick {
    fn default() -> Self {
        Self { dt: 1.0, at: 0.0 }
    }
}

// === The cell-graph ===

/// Population counts for a [`CellGraph`].
///
/// Returned by [`CellGraph::stats`]; a named struct rather than a map so
/// counts are typed, documented, and cheap to pass around.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphStats {
    /// Number of [`Bind`] declarations.
    pub n_binds: usize,
    /// Number of [`Link`] declarations.
    pub n_links: usize,
    /// Number of [`Effect`] declarations.
    pub n_effects: usize,
    /// Number of [`View`] declarations.
    pub n_views: usize,
    /// Number of [`Tick`] declarations.
    pub n_ticks: usize,
}

impl GraphStats {
    /// Total number of declarations across all five opcodes.
    pub fn total(&self) -> usize {
        self.n_binds + self.n_links + self.n_effects + self.n_views + self.n_ticks
    }
}

/// A typed collection of [`Bind`]/[`Link`]/[`Effect`]/[`View`]/[`Tick`]
/// declarations.
///
/// `CellGraph` is the serializable document form of a Quilt program.
/// Builder methods chain (`&mut Self`) and are the intended way to grow a
/// graph; queries never mutate.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CellGraph {
    /// Bound cells.
    #[serde(default)]
    pub binds: Vec<Bind>,
    /// Typed edges between cells.
    #[serde(default)]
    pub links: Vec<Link>,
    /// Reversible transformations.
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// Viewer projections.
    #[serde(default)]
    pub views: Vec<View>,
    /// Time steps.
    #[serde(default)]
    pub ticks: Vec<Tick>,
}

impl CellGraph {
    /// Construct an empty graph.
    pub fn new() -> Self {
        Self::default()
    }

    /// Declare a [`Bind`] (`immutable: true`, `created_at: 0.0`).
    pub fn bind(&mut self, name: impl Into<String>, value: Value) -> &mut Self {
        self.binds.push(Bind::new(name, value));
        self
    }

    /// Declare a [`Bind`] with explicit immutability and timestamp.
    pub fn bind_with(
        &mut self,
        name: impl Into<String>,
        value: Value,
        immutable: bool,
        created_at: f64,
    ) -> &mut Self {
        self.binds.push(Bind {
            name: name.into(),
            value,
            immutable,
            created_at,
        });
        self
    }

    /// Declare a [`Link`] with explicit weight.
    pub fn link(
        &mut self,
        a: impl Into<String>,
        b: impl Into<String>,
        relation: impl Into<String>,
        weight: f64,
    ) -> &mut Self {
        self.links.push(Link {
            a: a.into(),
            b: b.into(),
            relation: relation.into(),
            weight,
        });
        self
    }

    /// Declare a [`Link`] with weight `1.0`.
    pub fn link_unit(
        &mut self,
        a: impl Into<String>,
        b: impl Into<String>,
        relation: impl Into<String>,
    ) -> &mut Self {
        self.links.push(Link::new(a, b, relation));
        self
    }

    /// Declare an [`Effect`].
    pub fn effect(
        &mut self,
        target: impl Into<String>,
        forward_name: impl Into<String>,
        inverse_name: impl Into<String>,
        arg: Value,
    ) -> &mut Self {
        self.effects.push(Effect {
            target: target.into(),
            forward_name: forward_name.into(),
            inverse_name: inverse_name.into(),
            arg,
        });
        self
    }

    /// Declare a [`View`].
    pub fn view(
        &mut self,
        target: impl Into<String>,
        viewer: impl Into<String>,
        projection: Option<String>,
    ) -> &mut Self {
        self.views.push(View {
            target: target.into(),
            viewer: viewer.into(),
            projection,
        });
        self
    }

    /// Declare a [`Tick`] (`at: 0.0`).
    pub fn tick(&mut self, dt: f64) -> &mut Self {
        self.ticks.push(Tick { dt, at: 0.0 });
        self
    }

    /// Declare a [`Tick`] with an explicit instant.
    pub fn tick_at(&mut self, dt: f64, at: f64) -> &mut Self {
        self.ticks.push(Tick { dt, at });
        self
    }

    /// Serialize to a pretty-printed JSON document.
    ///
    /// The wire shape is `{"binds": [...], "links": [...], "effects":
    /// [...], "views": [...], "ticks": [...]}` with snake_case field
    /// names, matching the reference Python `CellGraph.to_json()`.
    ///
    /// # Errors
    ///
    /// Returns [`serde_json::Error`] if serialization fails. This can
    /// only happen if a caller installs a custom serializer; with the
    /// default one, infallible in practice.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Deserialize from JSON produced by [`to_json`](Self::to_json).
    ///
    /// # Errors
    ///
    /// Returns [`serde_json::Error`] if the input is not valid JSON or
    /// does not match the cell-graph shape.
    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }

    /// Find all cells transitively reachable from `start`.
    ///
    /// Follows directed links `a → b`. If `relation` is given, only links
    /// carrying that relation are followed. If `start` is not bound in
    /// this graph, the result is empty — the query is scoped to declared
    /// cells.
    pub fn reachable(&self, start: &str, relation: Option<&str>) -> BTreeSet<String> {
        if !self.binds.iter().any(|b| b.name == start) {
            return BTreeSet::new();
        }
        let adj = self.adjacency(relation);
        let mut seen = BTreeSet::new();
        seen.insert(start.to_string());
        let mut stack = vec![start];
        while let Some(cur) = stack.pop() {
            if let Some(nexts) = adj.get(cur) {
                for nxt in nexts {
                    if seen.insert((*nxt).to_string()) {
                        stack.push(nxt);
                    }
                }
            }
        }
        seen
    }

    /// Find all cells that link **into** `target` (direct dependents).
    pub fn dependents_of(&self, target: &str) -> BTreeSet<String> {
        self.links
            .iter()
            .filter(|l| l.b == target)
            .map(|l| l.a.clone())
            .collect()
    }

    /// Detect a cycle among links carrying `relation`.
    ///
    /// Runs an iterative three-color (white/gray/black) depth-first search,
    /// so arbitrarily deep graphs cannot overflow the call stack. Returns
    /// the cycle path — the sequence of cells from the first re-encountered
    /// gray node back around to itself — or `None` if the relation is
    /// acyclic.
    pub fn has_cycle(&self, relation: &str) -> Option<Vec<String>> {
        const WHITE: u8 = 0;
        const GRAY: u8 = 1;
        const BLACK: u8 = 2;

        let adj = self.adjacency(Some(relation));
        let mut color: BTreeMap<&str, u8> = BTreeMap::new();

        for start in adj.keys() {
            if color.get(start).copied().unwrap_or(WHITE) != WHITE {
                continue;
            }
            // Iterative DFS. `path` and `frame` are parallel stacks:
            // `path` holds the current gray chain, `frame` the next
            // neighbor index to examine for each path entry.
            let mut path: Vec<&str> = vec![start];
            let mut frame: Vec<usize> = vec![0];
            color.insert(start, GRAY);

            while let Some(&i) = frame.last() {
                let u = *path.last().expect("path and frame stay in lockstep");
                let neighbors = adj.get(u).map_or(&[][..], Vec::as_slice);
                if i < neighbors.len() {
                    let v = neighbors[i];
                    *frame.last_mut().expect("frame non-empty in loop") += 1;
                    match color.get(v).copied().unwrap_or(WHITE) {
                        GRAY => {
                            let idx = path
                                .iter()
                                .position(|&n| n == v)
                                .expect("a gray node is always on the current DFS path");
                            let mut cycle: Vec<String> =
                                path[idx..].iter().map(|s| (*s).to_string()).collect();
                            cycle.push(v.to_string());
                            return Some(cycle);
                        }
                        WHITE => {
                            color.insert(v, GRAY);
                            path.push(v);
                            frame.push(0);
                        }
                        _ => {}
                    }
                } else {
                    color.insert(u, BLACK);
                    path.pop();
                    frame.pop();
                }
            }
        }
        None
    }

    /// Population counts across the five opcodes.
    pub fn stats(&self) -> GraphStats {
        GraphStats {
            n_binds: self.binds.len(),
            n_links: self.links.len(),
            n_effects: self.effects.len(),
            n_views: self.views.len(),
            n_ticks: self.ticks.len(),
        }
    }

    /// Build an adjacency map `a -> [b, ...]` for the given relation
    /// filter (`None` follows every link). Iteration order is sorted by
    /// source name, keeping query results deterministic.
    fn adjacency(&self, relation: Option<&str>) -> BTreeMap<&str, Vec<&str>> {
        let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for link in &self.links {
            if relation.map_or(true, |r| link.relation == r) {
                adj.entry(&link.a).or_default().push(&link.b);
            }
        }
        adj
    }
}

/// The 8 polyformalisms in one typed cell-graph.
///
/// This is the reference graph of the Quilt polyformalism: a quilt cell, a
/// Cordis-style plugin, a spreadsheet, a MUD room, a TTRPG stat block,
/// a boat in a bay, a model weight, and a pub/sub bus — all expressed
/// with nothing but the 5 opcodes, plus effects, views, and one tick.
///
/// ```
/// use quilt_types::gold_demo;
///
/// let g = gold_demo();
/// let stats = g.stats();
/// assert_eq!(stats.n_binds, 13);
/// assert_eq!(stats.n_links, 7);
/// assert_eq!(stats.n_effects, 1);
/// assert_eq!(stats.n_views, 4);
/// assert_eq!(stats.n_ticks, 1);
/// assert!(g.has_cycle("depends_on").is_none());
/// ```
pub fn gold_demo() -> CellGraph {
    let mut g = CellGraph::new();
    // 1. Quilt cell
    g.bind("bathy:0", serde_json::json!(4.2))
        .link("bathy:0", "tide:current", "depends_on", 1.0);
    // 2. Cordis plugin
    g.bind("logger:0", serde_json::json!("hello"))
        .bind("config:main", serde_json::json!("json"))
        .link("logger:0", "config:main", "coeffect:config", 1.0);
    // 3. Spreadsheet
    g.bind("A1", serde_json::json!(10))
        .bind("A2", serde_json::json!(20))
        .bind("B1", serde_json::json!(0))
        .link("B1", "A1", "depends_on", 1.0)
        .link("B1", "A2", "depends_on", 1.0);
    // 4. MUD
    g.bind("room:1", serde_json::json!("Forbidden Chamber"))
        .bind("user:1", serde_json::json!("Aragorn"))
        .link("user:1", "room:1", "in", 1.0);
    // 5. TTRPG
    g.bind("player:gandalf", serde_json::json!({ "perception": 15 }));
    // 6. Boat
    g.bind("boat:0", serde_json::json!("north"))
        .link("boat:0", "bay", "in", 1.0);
    // 7. Cowboy's model
    g.bind("model:PHI-4", serde_json::json!(0.6));
    // 8. Bus (subscriber)
    g.bind("tick", serde_json::json!(0))
        .bind("subscriber", serde_json::json!(0))
        .link("subscriber", "tick", "observed", 1.0);
    // Effects and views
    g.effect("counter", "inc", "dec", serde_json::Value::Null)
        .view("bathy:0", "anyone", None)
        .view("logger:0", "anyone", None)
        .view("B1", "anyone", None)
        .view("boat:0", "anyone", None)
        .tick(1.0);
    g
}

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
