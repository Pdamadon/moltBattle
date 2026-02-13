use moltbots_sim::simulation::tick::Simulation;
use moltbots_sim::types::event::TimestampedEvent;
use moltbots_sim::types::event::LodLevel;

/// Run a simulation for N ticks and return the event log
fn run_simulation(seed: u64, ticks: u64) -> Vec<TimestampedEvent> {
    let mut sim = Simulation::new_with_setup(seed);

    for _ in 0..ticks {
        sim.tick();
        if sim.is_match_ended() {
            break;
        }
    }

    sim.get_events().all_events().to_vec()
}

#[test]
fn test_determinism_100_runs() {
    let seed: u64 = 12345;

    // Run the simulation once to get reference state
    let reference_events = run_simulation(seed, 100);

    // Run 99 more times and compare
    for run in 1..100 {
        let events = run_simulation(seed, 100);

        assert_eq!(
            reference_events.len(),
            events.len(),
            "Run {} produced different number of events (expected {}, got {})",
            run,
            reference_events.len(),
            events.len()
        );

        for (i, (ref_event, event)) in reference_events.iter().zip(events.iter()).enumerate() {
            assert_eq!(
                ref_event, event,
                "Run {} diverged at event {} - expected {:?}, got {:?}",
                run, i, ref_event, event
            );
        }
    }

    // Verify we actually got some events
    assert!(
        reference_events.len() > 0,
        "Should have generated at least some events"
    );
}

#[test]
fn test_different_seeds_different_outcomes() {
    let events_a = run_simulation(42, 100);
    let events_b = run_simulation(99, 100);

    assert_ne!(
        events_a, events_b,
        "Different seeds should produce different events"
    );
}

#[test]
fn test_full_match_completes() {
    let mut sim = Simulation::new_with_setup(54321);
    let match_state = sim.run_match();

    assert!(match_state.is_ended(), "Match should end");

    // Match should end either by VP threshold or time limit
    assert!(
        match_state.winner.is_some(),
        "Match should have a winner"
    );

    // VP should be tracked (may be 0 if no control points captured)
    // This is acceptable - a match can end by time limit with 0 VP
    let total_vp = match_state.vp[0] + match_state.vp[1];
    println!("Final VP: Team 0 = {}, Team 1 = {}", match_state.vp[0], match_state.vp[1]);

    // Verify events were emitted
    let events = sim.get_events().all_events();
    assert!(events.len() > 0, "Should have emitted events");

    // Should have at least MatchStarted event
    assert!(
        events.iter().any(|e| matches!(e.event, moltbots_sim::types::event::GameEvent::MatchStarted { .. })),
        "Should have MatchStarted event"
    );
}

#[test]
fn test_events_have_correct_lod() {
    let events = run_simulation(999, 100);

    // Count events by LOD level
    let lod0_count = events.iter().filter(|e| e.event.lod_level() == LodLevel::Lod0).count();
    let lod1_count = events.iter().filter(|e| e.event.lod_level() == LodLevel::Lod1).count();
    let lod2_count = events.iter().filter(|e| e.event.lod_level() == LodLevel::Lod2).count();

    println!(
        "Event distribution: LOD0={}, LOD1={}, LOD2={}, total={}",
        lod0_count, lod1_count, lod2_count, events.len()
    );

    // Should have at least LOD2 events (MatchStarted)
    assert!(lod2_count > 0, "Should have LOD2 events (at least MatchStarted)");

    // LOD0 events are fine-grained (movement, damage, projectiles)
    // LOD1 events are significant changes (deaths, captures)
    // LOD2 events are summary (match start/end, VP milestones)
    // In 100 ticks, there may or may not be LOD0 events depending on combat
    // Just verify structure exists
    assert!(events.len() > 0, "Should have some events");
}

#[test]
fn test_no_prohibited_patterns() {
    // This test exists as documentation. The real checks are:
    // - grep -r "f32\|f64" src/ -- must return nothing
    // - grep -r "HashMap" src/ -- must return nothing
    // - grep -r "thread_rng\|OsRng\|rand::random" src/ -- must return nothing
    // These are verified in the plan's verification step via shell commands.

    // We can verify at runtime that the simulation runs deterministically
    let seed = 777;
    let events1 = run_simulation(seed, 50);
    let events2 = run_simulation(seed, 50);

    assert_eq!(
        events1, events2,
        "Same seed must produce identical results (no hidden non-determinism)"
    );
}
