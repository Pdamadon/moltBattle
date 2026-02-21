use crate::replay::format::ReplayFile;
use crate::replay::snapshot::deserialize_world_state;
use crate::types::event::GameEvent;
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::path::Path;

/// Canonical unit type name from binary ID (v2.0+ PascalCase)
fn unit_type_name(id: u8) -> &'static str {
    match id {
        0 => "Worker",
        1 => "Marine",
        2 => "Marauder",
        3 => "Tank",
        4 => "Firebat",
        5 => "Scout",
        6 => "Disruptor",
        7 => "Sniper",
        _ => "Unknown",
    }
}

/// Canonical building type name from binary ID
fn building_type_name(id: u8) -> &'static str {
    match id {
        0 => "TownHall",
        1 => "Barracks",
        2 => "Armory",
        3 => "TechLab",
        4 => "Refinery",
        5 => "Turret",
        6 => "SupplyDepot",
        7 => "Watchtower",
        _ => "Unknown",
    }
}

/// Replay export metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportMetadata {
    seed: u64,
    map_width: u16,
    map_height: u16,
    duration_ticks: u64,
    winner: Option<u8>,
    win_reason: Option<String>,
    team_names: [String; 2],
    timestamp: u64,
    building_counts: [u32; 2],
    unit_counts: [u32; 2],
}

/// Per-tick action frame
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportFrame {
    tick: u64,
    team0_actions: serde_json::Value,
    team1_actions: serde_json::Value,
}

/// Snapshot in viewer-friendly format (matches TypeScript ObserveMessage)
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportSnapshot {
    tick: u64,
    units: Vec<ExportUnit>,
    resource_nodes: Vec<ExportResourceNode>,
    buildings: Vec<ExportBuilding>,
    team_resources: [ExportTeamResources; 2],
    team_upgrades: [ExportTeamUpgrades; 2],
    events: Vec<serde_json::Value>,
}

/// Unit ID matching TypeScript UnitId interface
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportUnitId {
    team: u8,
    index: u16,
}

/// Unit matching TypeScript UnitSnapshot interface
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportUnit {
    unit_id: ExportUnitId,
    unit_type: String,
    x: i32,
    y: i32,
    hp: i32,
    max_hp: i32,
    alive: bool,
}

/// Resource node matching TypeScript ResourceNodeSnapshot interface
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportResourceNode {
    id: u8,
    x: usize,
    y: usize,
    active: bool,
    respawn_ticks_remaining: u32,
    channeling_team: Option<u8>,
}

/// Building in viewer-friendly format
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportBuilding {
    building_id: u16,
    building_type: String,
    team: u8,
    x: usize,
    y: usize,
    hp: i32,
    max_hp: i32,
    is_constructing: bool,
    construction_progress: u32,
}

/// Per-team resources in viewer-friendly format
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportTeamResources {
    minerals: i32,
    gas: i32,
    supply_used: u32,
    supply_cap: u32,
    income_minerals_per_tick: f32,
    income_gas_per_tick: f32,
}

/// Per-team upgrades in viewer-friendly format
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportTeamUpgrades {
    weapon_level: u8,
    armor_level: u8,
    abilities: Vec<String>,
}

/// Complete export structure
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ReplayExport {
    metadata: ExportMetadata,
    frames: Vec<ExportFrame>,
    snapshots: Vec<ExportSnapshot>,
}

/// Map win_reason u8 to human-readable string
fn win_reason_name(reason: Option<u8>) -> Option<String> {
    match reason {
        Some(0) => Some("Forfeit".to_string()),
        Some(1) => Some("Elimination".to_string()),
        Some(2) => Some("Surrender".to_string()),
        Some(3) => Some("Draw".to_string()),
        Some(n) => Some(format!("Unknown({})", n)),
        None => None,
    }
}

/// Build the complete replay export structure from a loaded ReplayFile
fn build_replay_export(replay: &ReplayFile) -> Result<ReplayExport, Box<dyn Error>> {
    // Convert frames
    let frames: Vec<ExportFrame> = replay
        .frames
        .iter()
        .map(|f| {
            let team0_actions = serde_json::to_value(&f.team0_actions.to_actions()).unwrap_or(serde_json::Value::Null);
            let team1_actions = serde_json::to_value(&f.team1_actions.to_actions()).unwrap_or(serde_json::Value::Null);

            ExportFrame {
                tick: f.tick,
                team0_actions,
                team1_actions,
            }
        })
        .collect();

    // Track previous snapshot state for income calculation and event slicing
    let mut prev_minerals = [0i32; 2];
    let mut prev_gas = [0i32; 2];
    let mut prev_tick: u64 = 0;

    // Convert snapshots
    let snapshots: Vec<ExportSnapshot> = replay
        .snapshots
        .iter()
        .enumerate()
        .map(|(idx, s)| {
            // Deserialize world state data
            let world_data = deserialize_world_state(&s.serialized_state)
                .expect("Failed to deserialize snapshot");

            let current_tick = world_data.tick;

            // Convert units to match TypeScript UnitSnapshot
            let units: Vec<ExportUnit> = world_data
                .units
                .iter()
                .map(|u| {
                    ExportUnit {
                        unit_id: ExportUnitId {
                            team: u.unit_id.team,
                            index: u.unit_id.index,
                        },
                        unit_type: unit_type_name(u.unit_type).to_string(),
                        // Convert I20F12 fixed-point bits to integer grid coordinates
                        x: u.x >> 12,
                        y: u.y >> 12,
                        // Convert I16F16 fixed-point bits to integer HP
                        hp: u.hp_current >> 16,
                        max_hp: u.hp_max >> 16,
                        alive: u.alive,
                    }
                })
                .collect();

            // Convert resource nodes to match TypeScript ResourceNodeSnapshot
            let resource_nodes: Vec<ExportResourceNode> = world_data
                .resource_nodes
                .iter()
                .map(|rn| ExportResourceNode {
                    id: rn.id,
                    x: rn.position.0,
                    y: rn.position.1,
                    active: rn.available,
                    respawn_ticks_remaining: rn.respawn_timer,
                    channeling_team: None, // Snapshot doesn't track channeling state
                })
                .collect();

            // Convert buildings
            let buildings: Vec<ExportBuilding> = world_data
                .buildings
                .iter()
                .map(|b| ExportBuilding {
                    building_id: b.building_id,
                    building_type: building_type_name(b.building_type).to_string(),
                    team: b.team,
                    x: b.position.0,
                    y: b.position.1,
                    // Convert I16F16 fixed-point bits to integer HP
                    hp: b.hp_current >> 16,
                    max_hp: b.hp_max >> 16,
                    is_constructing: b.is_constructing,
                    construction_progress: b.construction_progress,
                })
                .collect();

            // Convert team resources with income rates
            let team_resources: [ExportTeamResources; 2] = [0usize, 1].map(|t| {
                let current_minerals = world_data.team_resources[t].minerals;
                let current_gas = world_data.team_resources[t].gas;

                let (income_minerals, income_gas) = if idx == 0 || current_tick == prev_tick {
                    (0.0, 0.0)
                } else {
                    let tick_delta = (current_tick - prev_tick) as f32;
                    (
                        (current_minerals - prev_minerals[t]) as f32 / tick_delta,
                        (current_gas - prev_gas[t]) as f32 / tick_delta,
                    )
                };

                ExportTeamResources {
                    minerals: current_minerals,
                    gas: current_gas,
                    supply_used: world_data.team_resources[t].supply_used,
                    supply_cap: world_data.team_resources[t].supply_cap,
                    income_minerals_per_tick: income_minerals,
                    income_gas_per_tick: income_gas,
                }
            });

            // Convert team upgrades
            let team_upgrades: [ExportTeamUpgrades; 2] = [0usize, 1].map(|t| {
                let data = &world_data.team_upgrades[t];
                let mut abilities = Vec::new();
                if data.unlocked_stim_pack { abilities.push("StimPack".to_string()); }
                if data.unlocked_siege_mode { abilities.push("SiegeMode".to_string()); }
                if data.unlocked_cloak { abilities.push("Cloak".to_string()); }

                ExportTeamUpgrades {
                    weapon_level: data.weapon_level,
                    armor_level: data.armor_level,
                    abilities,
                }
            });

            // Convert events: include events where tick > prev_snapshot_tick && tick <= current_tick
            // Format matches live-server EventSnapshot: {tick, event_type, data}
            let events: Vec<serde_json::Value> = world_data
                .events
                .iter()
                .filter(|e| {
                    if idx == 0 {
                        e.tick <= current_tick
                    } else {
                        e.tick > prev_tick && e.tick <= current_tick
                    }
                })
                .map(|e| {
                    // Map GameEvent variant to snake_case event_type string
                    // (replicates observation.rs EventSnapshot conversion)
                    let event_type = match &e.event {
                        GameEvent::MatchStarted { .. } => "match_started",
                        GameEvent::MatchEnded { .. } => "match_ended",
                        GameEvent::UnitDied { .. } => "unit_died",
                        GameEvent::UnitRespawned { .. } => "unit_respawned",
                        GameEvent::UnitUnderAttack { .. } => "unit_under_attack",
                        GameEvent::BuildingUnderAttack { .. } => "building_under_attack",
                        GameEvent::BuildingComplete { .. } => "building_complete",
                        GameEvent::BuildingDestroyed { .. } => "building_destroyed",
                        GameEvent::UnitProduced { .. } => "unit_produced",
                        GameEvent::UpgradeComplete { .. } => "upgrade_complete",
                        GameEvent::MineralPatchDepleted { .. } => "mineral_patch_depleted",
                        GameEvent::WorkerReassigned { .. } => "worker_reassigned",
                        GameEvent::TargetLost { .. } => "target_lost",
                        _ => "unknown",
                    };

                    // Serialize event, then unwrap the externally-tagged enum wrapper
                    // serde produces {"VariantName": {fields}} — viewer expects just {fields}
                    let serialized = serde_json::to_value(&e.event)
                        .unwrap_or(serde_json::Value::Null);
                    let inner_data = match &serialized {
                        serde_json::Value::Object(map) => {
                            map.values().next().cloned().unwrap_or(serde_json::Value::Null)
                        }
                        _ => serialized,
                    };

                    serde_json::json!({
                        "tick": e.tick,
                        "event_type": event_type,
                        "data": inner_data,
                    })
                })
                .collect();

            // Update tracking state for next snapshot
            prev_minerals = [
                world_data.team_resources[0].minerals,
                world_data.team_resources[1].minerals,
            ];
            prev_gas = [
                world_data.team_resources[0].gas,
                world_data.team_resources[1].gas,
            ];
            prev_tick = current_tick;

            ExportSnapshot {
                tick: current_tick,
                units,
                resource_nodes,
                buildings,
                team_resources,
                team_upgrades,
                events,
            }
        })
        .collect();

    // Build metadata from last snapshot for end-of-match counts
    let (building_counts, unit_counts, win_reason) = if let Some(last_snapshot) = snapshots.last() {
        let bc = [
            last_snapshot.buildings.iter().filter(|b| b.team == 0).count() as u32,
            last_snapshot.buildings.iter().filter(|b| b.team == 1).count() as u32,
        ];
        let uc = [
            last_snapshot.units.iter().filter(|u| u.unit_id.team == 0).count() as u32,
            last_snapshot.units.iter().filter(|u| u.unit_id.team == 1).count() as u32,
        ];
        // Get win_reason from last snapshot's match state in the binary data
        let last_binary = replay.snapshots.last()
            .and_then(|s| deserialize_world_state(&s.serialized_state).ok());
        let wr = last_binary
            .as_ref()
            .and_then(|wd| win_reason_name(wd.match_state.win_reason));
        (bc, uc, wr)
    } else {
        ([0, 0], [0, 0], None)
    };

    let metadata = ExportMetadata {
        seed: replay.metadata.seed,
        map_width: replay.metadata.map_width,
        map_height: replay.metadata.map_height,
        duration_ticks: replay.metadata.duration_ticks,
        winner: replay.metadata.winner,
        win_reason,
        team_names: replay.metadata.team_names.clone(),
        timestamp: replay.metadata.timestamp,
        building_counts,
        unit_counts,
    };

    Ok(ReplayExport {
        metadata,
        frames,
        snapshots,
    })
}

/// Export replay file to JSON on stdout
pub fn export_replay_to_json(path: &Path) -> Result<(), Box<dyn Error>> {
    let replay = ReplayFile::load(path)?;
    let export = build_replay_export(&replay)?;

    // Output JSON to stdout
    serde_json::to_writer_pretty(std::io::stdout(), &export)?;
    println!(); // Add newline at end

    Ok(())
}

/// Export replay file to JSON file at the given path
pub fn export_replay_to_json_file(replay: &ReplayFile, output_path: &Path) -> Result<(), Box<dyn Error>> {
    let export = build_replay_export(replay)?;
    let file = std::fs::File::create(output_path)?;
    serde_json::to_writer_pretty(file, &export)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::types::event::GameEvent;
    use crate::types::ids::UnitId;

    /// Helper: replicates the event conversion logic from build_replay_export
    /// to allow isolated unit testing without needing a full ReplayFile.
    fn convert_event_to_export(tick: u64, event: &GameEvent) -> serde_json::Value {
        let event_type = match event {
            GameEvent::MatchStarted { .. } => "match_started",
            GameEvent::MatchEnded { .. } => "match_ended",
            GameEvent::UnitDied { .. } => "unit_died",
            GameEvent::UnitRespawned { .. } => "unit_respawned",
            GameEvent::UnitUnderAttack { .. } => "unit_under_attack",
            GameEvent::BuildingUnderAttack { .. } => "building_under_attack",
            GameEvent::BuildingComplete { .. } => "building_complete",
            GameEvent::BuildingDestroyed { .. } => "building_destroyed",
            GameEvent::UnitProduced { .. } => "unit_produced",
            GameEvent::UpgradeComplete { .. } => "upgrade_complete",
            GameEvent::MineralPatchDepleted { .. } => "mineral_patch_depleted",
            GameEvent::WorkerReassigned { .. } => "worker_reassigned",
            GameEvent::TargetLost { .. } => "target_lost",
            _ => "unknown",
        };

        let serialized = serde_json::to_value(event).unwrap_or(serde_json::Value::Null);
        let inner_data = match &serialized {
            serde_json::Value::Object(map) => {
                map.values().next().cloned().unwrap_or(serde_json::Value::Null)
            }
            _ => serialized,
        };

        serde_json::json!({
            "tick": tick,
            "event_type": event_type,
            "data": inner_data,
        })
    }

    #[test]
    fn test_building_destroyed_event_format() {
        let event = GameEvent::BuildingDestroyed {
            building_id: 5,
            building_type: "Barracks".to_string(),
            team: 1,
            position: (10, 20),
        };

        let result = convert_event_to_export(100, &event);

        // Top-level structure: {tick, event_type, data}
        assert_eq!(result["tick"], 100);
        assert_eq!(result["event_type"], "building_destroyed");

        // Data contains unwrapped inner fields (NOT externally-tagged enum)
        assert_eq!(result["data"]["building_id"], 5);
        assert_eq!(result["data"]["building_type"], "Barracks");
        assert_eq!(result["data"]["team"], 1);
        assert_eq!(result["data"]["position"][0], 10);
        assert_eq!(result["data"]["position"][1], 20);

        // Verify data is NOT wrapped in enum tag
        assert!(result["data"]["BuildingDestroyed"].is_null(),
            "data should contain flat fields, not be wrapped in enum tag");
    }

    #[test]
    fn test_unit_under_attack_event_format() {
        let event = GameEvent::UnitUnderAttack {
            unit_id: UnitId::new(0, 3),
            attacker_id: UnitId::new(1, 7),
            pos: (30, 40),
        };

        let result = convert_event_to_export(200, &event);

        assert_eq!(result["tick"], 200);
        assert_eq!(result["event_type"], "unit_under_attack");

        // Viewer accesses data.pos, data.unit_id, data.attacker_id directly
        assert_eq!(result["data"]["pos"][0], 30);
        assert_eq!(result["data"]["pos"][1], 40);
        assert_eq!(result["data"]["unit_id"]["team"], 0);
        assert_eq!(result["data"]["unit_id"]["index"], 3);
        assert_eq!(result["data"]["attacker_id"]["team"], 1);
        assert_eq!(result["data"]["attacker_id"]["index"], 7);
    }

    #[test]
    fn test_building_under_attack_event_format() {
        let event = GameEvent::BuildingUnderAttack {
            building_id: 2,
            attacker_id: UnitId::new(1, 5),
            pos: (15, 25),
        };

        let result = convert_event_to_export(150, &event);

        assert_eq!(result["tick"], 150);
        assert_eq!(result["event_type"], "building_under_attack");

        // Viewer accesses data.pos, data.building_id, data.attacker_id
        assert_eq!(result["data"]["pos"][0], 15);
        assert_eq!(result["data"]["pos"][1], 25);
        assert_eq!(result["data"]["building_id"], 2);
        assert_eq!(result["data"]["attacker_id"]["team"], 1);
        assert_eq!(result["data"]["attacker_id"]["index"], 5);
    }

    #[test]
    fn test_unit_died_event_format() {
        let event = GameEvent::UnitDied {
            unit_id: UnitId::new(0, 2),
            killer_id: Some(UnitId::new(1, 4)),
        };

        let result = convert_event_to_export(300, &event);

        assert_eq!(result["event_type"], "unit_died");
        assert_eq!(result["data"]["unit_id"]["team"], 0);
        assert_eq!(result["data"]["unit_id"]["index"], 2);
        assert_eq!(result["data"]["killer_id"]["team"], 1);
        assert_eq!(result["data"]["killer_id"]["index"], 4);
    }

    #[test]
    fn test_lod0_event_maps_to_unknown() {
        // LOD0 events (fine-grained) should map to "unknown" event_type
        let event = GameEvent::DamageDealt {
            attacker_id: UnitId::new(0, 0),
            target_id: UnitId::new(1, 0),
            damage: 10,
            remaining_hp: 90,
        };

        let result = convert_event_to_export(50, &event);

        assert_eq!(result["event_type"], "unknown");
    }
}
