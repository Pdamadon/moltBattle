use crate::replay::format::ReplayFile;
use crate::replay::snapshot::deserialize_world_state;
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::path::Path;

/// Replay export metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportMetadata {
    seed: u64,
    map_width: u16,
    map_height: u16,
    duration_ticks: u64,
    winner: Option<u8>,
    final_vp: [u32; 2],
    team_names: [String; 2],
    timestamp: u64,
}

/// Per-tick action frame
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportFrame {
    tick: u64,
    team0_actions: serde_json::Value,
    team1_actions: serde_json::Value,
}

/// Snapshot in viewer-friendly format
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportSnapshot {
    tick: u64,
    units: Vec<ExportUnit>,
    control_points: Vec<ExportControlPoint>,
    resource_nodes: Vec<ExportResourceNode>,
    vp: [u32; 2],
}

/// Unit in viewer-friendly format
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportUnit {
    unit_id: String,
    unit_type: String,
    team: u8,
    x: i32,
    y: i32,
    hp: i32,
    max_hp: i32,
    alive: bool,
}

/// Control point in viewer-friendly format
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportControlPoint {
    id: u8,
    position: (usize, usize),
    owner: Option<u8>,
    capture_progress: i32,
}

/// Resource node in viewer-friendly format
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportResourceNode {
    id: u8,
    position: (usize, usize),
    available: bool,
    respawn_timer: u32,
}

/// Complete export structure
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ReplayExport {
    metadata: ExportMetadata,
    frames: Vec<ExportFrame>,
    snapshots: Vec<ExportSnapshot>,
}

/// Export replay file to JSON on stdout
pub fn export_replay_to_json(path: &Path) -> Result<(), Box<dyn Error>> {
    // Load replay file
    let replay = ReplayFile::load(path)?;

    // Convert metadata
    let metadata = ExportMetadata {
        seed: replay.metadata.seed,
        map_width: replay.metadata.map_width,
        map_height: replay.metadata.map_height,
        duration_ticks: replay.metadata.duration_ticks,
        winner: replay.metadata.winner,
        final_vp: replay.metadata.final_vp,
        team_names: replay.metadata.team_names.clone(),
        timestamp: replay.metadata.timestamp,
    };

    // Convert frames
    let frames: Vec<ExportFrame> = replay
        .frames
        .iter()
        .map(|f| {
            let team0_actions = serde_json::to_value(&f.team0_actions).unwrap_or(serde_json::Value::Null);
            let team1_actions = serde_json::to_value(&f.team1_actions).unwrap_or(serde_json::Value::Null);

            ExportFrame {
                tick: f.tick,
                team0_actions,
                team1_actions,
            }
        })
        .collect();

    // Convert snapshots
    let snapshots: Vec<ExportSnapshot> = replay
        .snapshots
        .iter()
        .map(|s| {
            // Deserialize world state data
            let world_data = deserialize_world_state(&s.serialized_state)
                .expect("Failed to deserialize snapshot");

            // Convert units
            let units = world_data
                .units
                .iter()
                .map(|u| {
                    let unit_type = match u.unit_type {
                        0 => "tank",
                        1 => "skirmisher",
                        2 => "disruptor",
                        3 => "scout",
                        _ => "unknown",
                    };

                    ExportUnit {
                        unit_id: format!("{}:{}", u.unit_id.team, u.unit_id.index),
                        unit_type: unit_type.to_string(),
                        team: u.team,
                        x: u.x,
                        y: u.y,
                        hp: u.hp_current,
                        max_hp: u.hp_max,
                        alive: u.alive,
                    }
                })
                .collect();

            // Convert control points
            let control_points = world_data
                .control_points
                .iter()
                .map(|cp| ExportControlPoint {
                    id: cp.id,
                    position: cp.position,
                    owner: cp.owner,
                    capture_progress: cp.capture_progress,
                })
                .collect();

            // Convert resource nodes
            let resource_nodes = world_data
                .resource_nodes
                .iter()
                .map(|rn| ExportResourceNode {
                    id: rn.id,
                    position: rn.position,
                    available: rn.available,
                    respawn_timer: rn.respawn_timer,
                })
                .collect();

            ExportSnapshot {
                tick: world_data.tick,
                units,
                control_points,
                resource_nodes,
                vp: world_data.match_state.vp,
            }
        })
        .collect();

    // Create export structure
    let export = ReplayExport {
        metadata,
        frames,
        snapshots,
    };

    // Output JSON to stdout
    serde_json::to_writer_pretty(std::io::stdout(), &export)?;
    println!(); // Add newline at end

    Ok(())
}
