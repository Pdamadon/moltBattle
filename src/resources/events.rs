use crate::types::event::{GameEvent, LodLevel, TimestampedEvent};
use bevy_ecs::prelude::Resource;

#[derive(Resource, Debug)]
pub struct EventLog {
    events: Vec<TimestampedEvent>,
    current_tick: u64,
}

impl EventLog {
    pub fn new() -> Self {
        Self {
            events: Vec::new(),
            current_tick: 0,
        }
    }

    /// Sets the current tick - called at start of each tick
    pub fn set_tick(&mut self, tick: u64) {
        self.current_tick = tick;
    }

    /// Emits an event with the current tick timestamp
    pub fn emit(&mut self, event: GameEvent) {
        self.events.push(TimestampedEvent {
            tick: self.current_tick,
            event,
        });
    }

    /// Returns events at or above the given LOD level
    /// LOD0 returns ALL events, LOD2 returns only summary events
    pub fn events_at_lod(&self, max_lod: LodLevel) -> Vec<&TimestampedEvent> {
        self.events
            .iter()
            .filter(|e| e.event.lod_level() >= max_lod)
            .collect()
    }

    /// Returns the full event log
    pub fn all_events(&self) -> &[TimestampedEvent] {
        &self.events
    }

    /// Clears all events (for between-match reset)
    pub fn clear(&mut self) {
        self.events.clear();
        self.current_tick = 0;
    }

    /// Drains events since the specified tick (for streaming to viewers)
    pub fn drain_since(&mut self, since_tick: u64) -> Vec<TimestampedEvent> {
        let split_index = self
            .events
            .iter()
            .position(|e| e.tick >= since_tick)
            .unwrap_or(self.events.len());

        self.events.drain(split_index..).collect()
    }
}

impl Default for EventLog {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::UnitId;

    #[test]
    fn test_lod_filtering() {
        let mut log = EventLog::new();
        log.set_tick(0);

        // Emit events at all LOD levels
        log.emit(GameEvent::MatchStarted { seed: 42, tick: 0 }); // LOD2
        log.emit(GameEvent::UnitMoved {
            unit_id: UnitId::new(0, 0),
            from: (0, 0),
            to: (1, 1),
        }); // LOD0
        log.emit(GameEvent::UnitDied {
            unit_id: UnitId::new(0, 0),
            killer_id: Some(UnitId::new(0, 1)),
        }); // LOD1
        log.emit(GameEvent::DamageDealt {
            attacker_id: UnitId::new(0, 1),
            target_id: UnitId::new(0, 0),
            damage: 100,
            remaining_hp: 0,
        }); // LOD0
        log.emit(GameEvent::MatchEnded {
            winner: Some(0),
            final_vp: [500, 300],
            reason: 0,
        }); // LOD2

        // LOD0 returns all events
        let lod0_events = log.events_at_lod(LodLevel::Lod0);
        assert_eq!(lod0_events.len(), 5, "LOD0 should return all events");

        // LOD1 returns LOD1 and LOD2 events
        let lod1_events = log.events_at_lod(LodLevel::Lod1);
        assert_eq!(
            lod1_events.len(),
            3,
            "LOD1 should return LOD1 and LOD2 events"
        );

        // LOD2 returns only LOD2 events
        let lod2_events = log.events_at_lod(LodLevel::Lod2);
        assert_eq!(lod2_events.len(), 2, "LOD2 should return only summary events");

        // Verify LOD2 events are MatchStarted and MatchEnded
        assert!(matches!(
            lod2_events[0].event,
            GameEvent::MatchStarted { .. }
        ));
        assert!(matches!(
            lod2_events[1].event,
            GameEvent::MatchEnded { .. }
        ));
    }

    #[test]
    fn test_event_timestamping() {
        let mut log = EventLog::new();
        log.set_tick(42);

        log.emit(GameEvent::MatchStarted { seed: 123, tick: 42 });

        let events = log.all_events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].tick, 42, "Event should have tick 42");
    }

    #[test]
    fn test_drain_since() {
        let mut log = EventLog::new();

        // Emit events across multiple ticks
        log.set_tick(10);
        log.emit(GameEvent::MatchStarted { seed: 42, tick: 10 });

        log.set_tick(20);
        log.emit(GameEvent::UnitMoved {
            unit_id: UnitId::new(0, 0),
            from: (0, 0),
            to: (1, 1),
        });

        log.set_tick(30);
        log.emit(GameEvent::UnitDied {
            unit_id: UnitId::new(0, 0),
            killer_id: None,
        });

        log.set_tick(40);
        log.emit(GameEvent::MatchEnded {
            winner: Some(0),
            final_vp: [500, 300],
            reason: 0,
        });

        // Drain events from tick 20 onward
        let drained = log.drain_since(20);
        assert_eq!(drained.len(), 3, "Should drain 3 events (tick 20, 30, 40)");
        assert_eq!(drained[0].tick, 20);
        assert_eq!(drained[1].tick, 30);
        assert_eq!(drained[2].tick, 40);

        // Only the first event (tick 10) should remain
        assert_eq!(log.all_events().len(), 1);
        assert_eq!(log.all_events()[0].tick, 10);
    }
}
