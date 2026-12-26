//! Integration tests for quilt-types: the DECLARATION layer of Quilt.

use quilt_types::{gold_demo, Bind, CellGraph, Effect, GraphStats, Link, Tick, View};
use serde_json::json;

// === 1. Opcode serde ===

#[test]
fn bind_serde_round_trip() {
    let b = Bind::new("bathy:0", json!(4.2));
    let s = serde_json::to_string(&b).unwrap();
    let b2: Bind = serde_json::from_str(&s).unwrap();
    assert_eq!(b, b2);
    assert!(b2.immutable);
    assert_eq!(b2.created_at, 0.0);
}

#[test]
fn link_serde_default_weight() {
    let l = Link::new("a", "b", "depends_on");
    let v = serde_json::to_value(&l).unwrap();
    assert_eq!(v["weight"], json!(1.0));
    let l2: Link = serde_json::from_value(v).unwrap();
    assert_eq!(l, l2);
}

#[test]
fn effect_view_tick_serde() {
    let e = Effect {
        target: "counter".into(),
        forward_name: "inc".into(),
        inverse_name: "dec".into(),
        arg: json!({"by": 1}),
    };
    let e2: Effect = serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
    assert_eq!(e, e2);

    let v = View {
        target: "B1".into(),
        viewer: "anyone".into(),
        projection: Some("summary".into()),
    };
    let v2: View = serde_json::from_str(&serde_json::to_string(&v).unwrap()).unwrap();
    assert_eq!(v, v2);

    let t: Tick = serde_json::from_str("{}").unwrap();
    assert_eq!(t, Tick { dt: 1.0, at: 0.0 });
}

// === 2. Builders ===

#[test]
fn builder_chain() {
    let mut g = CellGraph::new();
    g.bind("x", json!(1))
        .bind_with("y", json!(2), false, 42.0)
        .link_unit("x", "y", "depends_on")
        .effect("x", "inc", "dec", json!(null))
        .view("x", "world", None)
        .tick_at(0.5, 100.0);
    let stats = g.stats();
    assert_eq!(
        stats,
        GraphStats {
            n_binds: 2,
            n_links: 1,
            n_effects: 1,
            n_views: 1,
            n_ticks: 1,
        }
    );
    assert!(!g.binds[1].immutable);
    assert_eq!(g.binds[1].created_at, 42.0);
    assert_eq!(g.ticks[0].at, 100.0);
}

// === 3. Graph round-trip ===

#[test]
fn graph_round_trip() {
    let mut g = CellGraph::new();
    g.bind("A1", json!(10))
        .link("B1", "A1", "depends_on", 2.5)
        .effect("B1", "f", "f_inv", json!([1, 2, 3]))
        .view("B1", "anyone", Some("public".into()))
        .tick(1.0);
    let g2 = CellGraph::from_json(&g.to_json().unwrap()).unwrap();
    assert_eq!(g, g2);
}

#[test]
fn byte_identical_re_serialization() {
    let mut g = CellGraph::new();
    g.bind("bathy:0", json!(4.2))
        .link("bathy:0", "tide:current", "depends_on", 1.0)
        .tick(1.0);
    let j1 = g.to_json().unwrap();
    let g2 = CellGraph::from_json(&j1).unwrap();
    let j2 = g2.to_json().unwrap();
    assert_eq!(j1, j2);
}

#[test]
fn empty_graph_serializes_and_deserializes() {
    let g = CellGraph::new();
    let g2 = CellGraph::from_json(&g.to_json().unwrap()).unwrap();
    assert_eq!(g, g2);
    assert_eq!(g2.stats().total(), 0);
}

// === 4. Queries ===

#[test]
fn transitive_closure() {
    let mut g = CellGraph::new();
    g.bind("a", json!(1))
        .bind("b", json!(2))
        .bind("c", json!(3))
        .link_unit("a", "b", "depends_on")
        .link_unit("b", "c", "depends_on");
    let r = g.reachable("a", None);
    assert_eq!(
        r,
        ["a".to_string(), "b".to_string(), "c".to_string()]
            .into_iter()
            .collect()
    );
}

#[test]
fn relation_filter() {
    let mut g = CellGraph::new();
    g.bind("a", json!(1))
        .bind("b", json!(2))
        .bind("c", json!(3))
        .link_unit("a", "b", "depends_on")
        .link_unit("a", "c", "in");
    // Only the depends_on edge is followed.
    let r = g.reachable("a", Some("depends_on"));
    assert_eq!(r, ["a".to_string(), "b".to_string()].into_iter().collect());
    // No relation filter follows both.
    let r_all = g.reachable("a", None);
    assert_eq!(r_all.len(), 3);
}

#[test]
fn unbound_start_yields_empty() {
    let mut g = CellGraph::new();
    g.bind("a", json!(1)).link_unit("a", "b", "depends_on");
    assert!(g.reachable("ghost", None).is_empty());
}

#[test]
fn dependents_of() {
    let mut g = CellGraph::new();
    g.bind("A1", json!(10))
        .bind("A2", json!(20))
        .bind("B1", json!(0))
        .link_unit("B1", "A1", "depends_on")
        .link_unit("B1", "A2", "depends_on")
        .link_unit("C1", "A1", "depends_on");
    let d = g.dependents_of("A1");
    assert_eq!(
        d,
        ["B1".to_string(), "C1".to_string()].into_iter().collect()
    );
    assert!(g.dependents_of("nobody").is_empty());
}

#[test]
fn cycle_path_reported() {
    let mut g = CellGraph::new();
    g.bind("x", json!(1))
        .bind("y", json!(2))
        .bind("z", json!(3))
        .link_unit("x", "y", "depends_on")
        .link_unit("y", "z", "depends_on")
        .link_unit("z", "x", "depends_on");
    let cyc = g.has_cycle("depends_on");
    assert!(cyc.is_some());
    let cyc = cyc.unwrap();
    assert_eq!(cyc.len(), 4, "cycle path returns to its origin: {cyc:?}");
    assert_eq!(cyc.first(), cyc.last());
    for w in cyc.windows(2) {
        let (from, to) = (&w[0], &w[1]);
        assert!(
            g.links
                .iter()
                .any(|l| l.a == *from && l.b == *to && l.relation == "depends_on"),
            "edge {from} -> {to} must exist"
        );
    }
}

#[test]
fn self_loop_is_cycle() {
    let mut g = CellGraph::new();
    g.bind("x", json!(1)).link_unit("x", "x", "depends_on");
    let cyc = g.has_cycle("depends_on");
    assert_eq!(cyc, Some(vec!["x".to_string(), "x".to_string()]));
}

#[test]
fn acyclic_graph_yields_none() {
    let mut g = CellGraph::new();
    g.bind("a", json!(1))
        .bind("b", json!(2))
        .link_unit("a", "b", "depends_on");
    assert!(g.has_cycle("depends_on").is_none());
}

#[test]
fn cycle_in_other_relation_ignored() {
    let mut g = CellGraph::new();
    g.bind("x", json!(1))
        .bind("y", json!(2))
        .link_unit("x", "y", "depends_on")
        .link_unit("y", "x", "in"); // back-edge under a different relation
    assert!(g.has_cycle("depends_on").is_none());
    assert!(g.has_cycle("in").is_none());

    // A real cycle under "in" must not leak into "depends_on".
    let mut h = CellGraph::new();
    h.bind("x", json!(1))
        .bind("y", json!(2))
        .link_unit("x", "y", "in")
        .link_unit("y", "x", "in");
    assert!(h.has_cycle("depends_on").is_none());
    assert!(h.has_cycle("in").is_some());
}

#[test]
fn stats_counts() {
    let g = gold_demo();
    let s = g.stats();
    assert_eq!(s.n_binds, 13);
    assert_eq!(s.n_links, 7);
    assert_eq!(s.n_effects, 1);
    assert_eq!(s.n_views, 4);
    assert_eq!(s.n_ticks, 1);
    assert_eq!(s.total(), 26);
}

// === 5. The gold demo ===

#[test]
fn gold_demo_queries() {
    let g = gold_demo();
    // Spreadsheet closure: B1 -> A1, A2 (2 hops) but not back.
    assert_eq!(g.reachable("B1", Some("depends_on")).len(), 3);
    assert_eq!(
        g.dependents_of("A1"),
        ["B1".to_string()].into_iter().collect()
    );
    assert!(g.has_cycle("depends_on").is_none());
    // The relation filter keeps "in"/"observed"/"coeffect:config" out.
    let r = g.reachable("user:1", Some("depends_on"));
    assert_eq!(r, ["user:1".to_string()].into_iter().collect());
    // ...but "in" reaches the room.
    let r_in = g.reachable("user:1", Some("in"));
    assert_eq!(
        r_in,
        ["room:1".to_string(), "user:1".to_string()]
            .into_iter()
            .collect()
    );
}

#[test]
fn gold_demo_serde_shape_matches_reference() {
    let g = gold_demo();
    let v = serde_json::to_value(&g).unwrap();
    assert!(v["binds"].is_array());
    assert_eq!(v["binds"].as_array().unwrap().len(), 13);
    // snake_case field names, matching the Python reference wire shape.
    let b0 = &v["binds"][0];
    assert_eq!(b0["name"], json!("bathy:0"));
    assert!(b0.get("immutable").is_some());
    assert!(b0.get("created_at").is_some());
    let l0 = &v["links"][0];
    assert!(l0.get("relation").is_some());
    assert!(l0.get("weight").is_some());
}

#[test]
fn non_finite_numbers_are_refused_on_save() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut g = CellGraph::new();
        g.link("a", "b", "depends_on", bad);
        assert!(g.to_json().is_err(), "weight {bad}");
        assert!(serde_json::to_string(&g).is_err());
        let mut g = CellGraph::new();
        g.tick_at(bad, 0.0);
        assert!(g.to_json().is_err(), "dt {bad}");
        let mut g = CellGraph::new();
        g.bind_with("a", serde_json::json!(1), true, bad);
        assert!(g.to_json().is_err(), "created_at {bad}");
    }
}

#[test]
fn finite_numbers_load_back_bit_for_bit() {
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut g = CellGraph::new();
    while g.links.len() < 2000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let w = f64::from_bits(seed);
        if w.is_finite() {
            g.link("a", "b", "r", w);
        }
    }
    let back = CellGraph::from_json(&g.to_json().unwrap()).unwrap();
    for (x, y) in g.links.iter().zip(&back.links) {
        assert_eq!(x.weight.to_bits(), y.weight.to_bits(), "{}", x.weight);
    }
}
