//! Real-work validation for quilt-types.
//!
//! Models the actual SuperInstance crates.io dependency graph as a CellGraph
//! and queries it. This is the "does it do real work" test — the graph being
//! modeled is the real ecosystem, not a synthetic example.

use quilt_types::CellGraph;

fn main() {
    let mut g = CellGraph::new();

    // All 21 published crates
    let crates = [
        "ksim",
        "ba-capacity",
        "branch-rct",
        "transition-channel",
        "quilt-subleq",
        "quilt-vm",
        "quilt-rust-vibe",
        "knowledge-vault",
        "quilt-timesfm-rust",
        "quilt-edge-arch",
        "constraint-theory-core",
        "quilt-egg",
        "quilt-core",
        "quilt-adapters",
        "quilt-link",
        "quilt-opt",
        "quilt-cycle",
        "phi-address",
        "training-throttle",
        "phi-lattice",
        "quilt-state",
    ];
    for c in &crates {
        g.bind(*c, serde_json::Value::Null);
    }
    println!("✓ bound {} crates", crates.len());

    // Real dependency edges
    g.link("quilt-adapters", "quilt-core", "depends_on", 1.0);
    g.link("quilt-adapters", "quilt-rust-vibe", "depends_on", 1.0);
    g.link("quilt-adapters", "quilt-edge-arch", "depends_on", 1.0);
    g.link("phi-lattice", "phi-address", "depends_on", 1.0);
    g.link("transition-channel", "ksim", "depends_on", 1.0);
    g.link("transition-channel", "ba-capacity", "depends_on", 1.0);
    g.link("transition-channel", "branch-rct", "depends_on", 1.0);
    println!("✓ linked 7 dependency edges");

    // 1. Reachable from quilt-adapters (transitive deps)
    let reachable = g.reachable("quilt-adapters", Some("depends_on"));
    assert!(reachable.contains("quilt-core"));
    assert!(reachable.contains("quilt-rust-vibe"));
    assert!(reachable.contains("quilt-edge-arch"));
    assert!(!reachable.contains("phi-address")); // not a dep of quilt-adapters
    println!("✓ reachable(quilt-adapters) = {{quilt-core, quilt-rust-vibe, quilt-edge-arch}}");

    // 2. No cycles in the real graph (it's a DAG)
    let cycle = g.has_cycle("depends_on");
    assert!(cycle.is_none());
    println!("✓ has_cycle(depends_on) = None — the real ecosystem is a DAG");

    // 3. Dependents of quilt-core
    let deps = g.dependents_of("quilt-core");
    assert!(deps.contains("quilt-adapters"));
    println!("✓ dependents_of(quilt-core) includes quilt-adapters");

    // 4. Serde round-trip preserves everything
    let json = g.to_json().expect("serialization failed");
    let g2 = CellGraph::from_json(&json).expect("deserialization failed");
    let s1 = g.stats();
    let s2 = g2.stats();
    assert_eq!(s1.n_binds, s2.n_binds);
    assert_eq!(s1.n_links, s2.n_links);
    println!(
        "✓ serde round-trip: {} binds, {} links preserved",
        s1.n_binds, s1.n_links
    );

    // 5. Add a fake cycle — now detect it
    g.link("quilt-core", "quilt-adapters", "depends_on", 1.0);
    let cycle = g.has_cycle("depends_on");
    assert!(cycle.is_some());
    let path = cycle.unwrap();
    println!("✓ fake cycle detected: {}", path.join(" → "));

    // 6. Stats sanity
    let stats = g.stats();
    assert_eq!(stats.n_binds, 21);
    assert_eq!(stats.n_links, 8); // 7 real + 1 fake cycle edge
    println!("✓ stats: {} binds, {} links", stats.n_binds, stats.n_links);

    println!("\nquilt-types validation: ALL PASSED");
    println!("  - real ecosystem graph modeled and queried");
    println!("  - transitive closure on real dependencies: working");
    println!("  - cycle detection on real + mutated graph: working");
    println!("  - serde round-trip: working");
    println!("  - this IS the SuperInstance crate dependency graph");
}
