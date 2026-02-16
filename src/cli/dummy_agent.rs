use crate::server::protocol::{ClientMessage, ControlPointSnapshot, ServerMessage, UnitAction, UnitSnapshot};
use crate::types::ids::UnitId;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::{connect_async, tungstenite::Message};

#[derive(Debug, Clone)]
pub struct MatchResult {
    pub winner: u8,
    pub final_vp: [u32; 2],
    pub duration_ticks: u64,
}

/// Run a dummy agent that connects to the server and plays randomly
pub async fn run_dummy_agent(
    server_url: &str,
    agent_name: &str,
) -> Result<MatchResult, Box<dyn std::error::Error + Send + Sync>> {
    tracing::debug!("Dummy agent {} connecting to {}", agent_name, server_url);

    // Connect to WebSocket
    let (ws_stream, _) = connect_async(server_url).await?;
    let (mut sender, mut receiver) = ws_stream.split();

    // Send Register message
    let register_msg = ClientMessage::Register {
        agent_name: agent_name.to_string(),
        version: "1.0".to_string(),
    };
    let register_json = serde_json::to_string(&register_msg)?;
    sender.send(Message::Text(register_json.into())).await?;

    // Wait for Registered response
    let msg = tokio::time::timeout(std::time::Duration::from_secs(30), receiver.next())
        .await?
        .ok_or("Connection closed")??;

    let _agent_id = match msg {
        Message::Text(text) => {
            let server_msg: ServerMessage = serde_json::from_str(&text)?;
            match server_msg {
                ServerMessage::Registered { agent_id } => {
                    tracing::debug!("Agent {} registered with ID {}", agent_name, agent_id);
                    agent_id
                }
                _ => return Err("Expected Registered message".into()),
            }
        }
        _ => return Err("Expected text message".into()),
    };

    // Send Queue message
    let queue_msg = ClientMessage::Queue {};
    let queue_json = serde_json::to_string(&queue_msg)?;
    sender.send(Message::Text(queue_json.into())).await?;

    // Wait for Queued response
    let msg = tokio::time::timeout(std::time::Duration::from_secs(30), receiver.next())
        .await?
        .ok_or("Connection closed")??;

    match msg {
        Message::Text(text) => {
            let server_msg: ServerMessage = serde_json::from_str(&text)?;
            match server_msg {
                ServerMessage::Queued { position } => {
                    tracing::debug!("Agent {} queued at position {}", agent_name, position);
                }
                _ => return Err("Expected Queued message".into()),
            }
        }
        _ => return Err("Expected text message".into()),
    };

    // Wait for MatchStart
    let msg = tokio::time::timeout(std::time::Duration::from_secs(30), receiver.next())
        .await?
        .ok_or("Connection closed")??;

    let (my_team, my_unit_ids) = match msg {
        Message::Text(text) => {
            let server_msg: ServerMessage = serde_json::from_str(&text)?;
            match server_msg {
                ServerMessage::MatchStart { team, units, .. } => {
                    let unit_ids: Vec<UnitId> = units.iter().map(|u| u.unit_id).collect();
                    tracing::debug!(
                        "Agent {} assigned to team {} with {} units",
                        agent_name,
                        team,
                        unit_ids.len()
                    );
                    (team, unit_ids)
                }
                _ => return Err("Expected MatchStart message".into()),
            }
        }
        _ => return Err("Expected text message".into()),
    };

    // Game loop - use simple pseudo-random based on time
    // Note: This is the agent's RNG, not the simulation RNG, so std randomness is fine
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};

    let random_state = RandomState::new();
    let mut rng_seed = random_state.build_hasher().finish();

    loop {
        let msg = tokio::time::timeout(std::time::Duration::from_secs(30), receiver.next())
            .await?
            .ok_or("Connection closed")??;

        match msg {
            Message::Text(text) => {
                let server_msg: ServerMessage = serde_json::from_str(&text)?;

                match server_msg {
                    ServerMessage::Observe {
                        tick,
                        units,
                        control_points,
                        vp,
                        ..
                    } => {
                        // Generate actions for each of our units
                        let actions = generate_random_actions(
                            &my_unit_ids,
                            &units,
                            &control_points,
                            my_team,
                            &mut rng_seed,
                        );

                        if tick < 3 {
                            tracing::info!(
                                "Agent {} tick {} CPs: {:?}, actions: {:?}",
                                agent_name, tick,
                                control_points.iter().map(|cp| (cp.id, cp.x, cp.y, cp.owner)).collect::<Vec<_>>(),
                                actions
                            );
                        }

                        // Send actions
                        let action_msg = ClientMessage::Action { tick, actions };
                        let action_json = serde_json::to_string(&action_msg)?;
                        sender.send(Message::Text(action_json.into())).await?;

                        tracing::trace!(
                            "Agent {} sent actions for tick {} (VP: {:?})",
                            agent_name,
                            tick,
                            vp
                        );
                    }

                    ServerMessage::MatchEnd {
                        winner,
                        final_vp,
                        reason,
                    } => {
                        tracing::info!(
                            "Agent {} match ended: winner={}, reason={}, final_vp={:?}",
                            agent_name,
                            winner,
                            reason,
                            final_vp
                        );

                        // Assume match duration is the current tick (we don't track it precisely)
                        return Ok(MatchResult {
                            winner,
                            final_vp,
                            duration_ticks: 0, // Will be set by caller if needed
                        });
                    }

                    ServerMessage::Error { code, message, tick } => {
                        tracing::warn!(
                            "Agent {} received error: code={}, message={}, tick={:?}",
                            agent_name,
                            code,
                            message,
                            tick
                        );
                        // Continue playing despite errors
                    }

                    ServerMessage::ActionAck { .. } => {
                        // Ignore action acks
                    }

                    _ => {
                        tracing::debug!("Agent {} received unexpected message: {:?}", agent_name, server_msg);
                    }
                }
            }

            Message::Close(_) => {
                tracing::info!("Agent {} connection closed by server", agent_name);
                return Err("Connection closed before MatchEnd".into());
            }

            _ => {
                // Ignore other message types
            }
        }
    }
}

/// Generate actions for units with basic tactical awareness
fn generate_random_actions(
    my_unit_ids: &[UnitId],
    visible_units: &[UnitSnapshot],
    control_points: &[ControlPointSnapshot],
    my_team: u8,
    rng_seed: &mut u64,
) -> Vec<UnitAction> {
    let mut actions = Vec::new();

    // Find our alive units in the observation
    let my_alive_units: Vec<&UnitSnapshot> = visible_units
        .iter()
        .filter(|u| my_unit_ids.contains(&u.unit_id) && u.alive)
        .collect();

    // Find visible enemies
    let enemy_units: Vec<&UnitSnapshot> = visible_units
        .iter()
        .filter(|u| !my_unit_ids.contains(&u.unit_id) && u.alive)
        .collect();

    // Find unowned or enemy-owned control points worth contesting
    let target_cps: Vec<&ControlPointSnapshot> = control_points
        .iter()
        .filter(|cp| cp.owner != Some(my_team))
        .collect();

    for (i, unit) in my_alive_units.iter().enumerate() {
        let action = generate_action_for_unit(
            unit, &enemy_units, &target_cps, my_team, i, rng_seed,
        );
        actions.push(action);
    }

    actions
}

/// Simple LCG random number generator
fn next_random(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    *seed
}

/// Generate an action for a single unit with tactical priorities:
/// 1. Attack nearby enemies
/// 2. Move toward nearest unowned control point
/// 3. Hold position (already on a CP)
fn generate_action_for_unit(
    unit: &UnitSnapshot,
    enemies: &[&UnitSnapshot],
    target_cps: &[&ControlPointSnapshot],
    _my_team: u8,
    unit_index: usize,
    rng_seed: &mut u64,
) -> UnitAction {
    // Priority 1: Attack nearby enemies (within ~6 cells manhattan distance)
    let mut closest_enemy: Option<(&UnitSnapshot, i32)> = None;
    for enemy in enemies {
        let dist = (enemy.x as i32 - unit.x as i32).abs() + (enemy.y as i32 - unit.y as i32).abs();
        if dist <= 6 {
            if closest_enemy.is_none() || dist < closest_enemy.unwrap().1 {
                closest_enemy = Some((enemy, dist));
            }
        }
    }

    if let Some((enemy, _)) = closest_enemy {
        return UnitAction::Attack {
            unit_id: unit.unit_id,
            target_id: enemy.unit_id,
        };
    }

    // Priority 2: Move toward a control point
    // Distribute units: first 2 units go to CP by unit_index, rest go to nearest
    if !target_cps.is_empty() {
        let cp = if unit_index < target_cps.len() {
            target_cps[unit_index]
        } else {
            // Go to nearest unowned CP
            target_cps.iter().min_by_key(|cp| {
                (cp.x as i32 - unit.x as i32).abs() + (cp.y as i32 - unit.y as i32).abs()
            }).unwrap()
        };

        return UnitAction::Move {
            unit_id: unit.unit_id,
            target_x: cp.x,
            target_y: cp.y,
        };
    }

    // Priority 3: All CPs owned — random patrol or hold
    let roll = (next_random(rng_seed) % 100) as u32;
    if roll < 30 {
        let target_x = (next_random(rng_seed) % 64) as u16;
        let target_y = (next_random(rng_seed) % 64) as u16;
        UnitAction::Move {
            unit_id: unit.unit_id,
            target_x,
            target_y,
        }
    } else {
        UnitAction::Hold {
            unit_id: unit.unit_id,
        }
    }
}
