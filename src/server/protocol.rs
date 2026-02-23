use crate::types::ids::UnitId;
use serde::{Deserialize, Serialize};

/// Messages sent from agent to server
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// Agent identifies itself
    Register {
        agent_name: String,
        version: String,
    },
    /// Agent requests matchmaking
    Queue {},
    /// Per-tick unit commands
    Action {
        tick: u64,
        actions: Vec<UnitAction>,
    },
    /// Graceful disconnect
    Disconnect { reason: String },
    /// Agent surrenders the match
    Surrender {},
    /// Agent challenges another agent to a match
    Challenge { target_agent_id: String },
    /// Agent accepts a received challenge
    ChallengeAccept { challenge_id: String },
    /// Agent declines a received challenge
    ChallengeDecline { challenge_id: String },
}

/// Messages sent from server to agent
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    /// Confirms registration with assigned UUID
    Registered { agent_id: String },
    /// Confirms queue entry
    Queued { position: u32 },
    /// Match begins, includes team assignment and initial unit info
    MatchStart {
        match_id: String,
        team: u8,
        map_width: u16,
        map_height: u16,
        units: Vec<UnitInfo>,
    },
    /// Per-tick fog-of-war filtered game state
    Observe {
        tick: u64,
        units: Vec<UnitSnapshot>,
        resource_nodes: Vec<ResourceNodeSnapshot>,
        building_counts: [u32; 2],
        energy: u32,
        events: Vec<EventSnapshot>,
        minerals: i32,
        gas: i32,
        supply_used: u32,
        supply_cap: u32,
        buildings: Vec<BuildingSnapshot>,
        upgrades: Vec<String>,
        production_queues: Vec<ProductionQueueSnapshot>,
        #[serde(default)]
        can_afford: Vec<String>,
        #[serde(default)]
        visibility_grid: Vec<u8>,
    },
    /// Confirms actions received for tick
    ActionAck { tick: u64 },
    /// Descriptive error
    Error {
        code: String,
        message: String,
        tick: Option<u64>,
    },
    /// Match result
    MatchEnd {
        winner: Option<u8>,
        reason: String,
        building_counts: [u32; 2],
        unit_counts: [u32; 2],
    },
    /// Challenge sent confirmation (to challenger)
    ChallengeSent { challenge_id: String, target_name: String },
    /// Challenge received notification (to target)
    ChallengeReceived { challenge_id: String, challenger_name: String },
    /// Challenge was accepted (to both parties)
    ChallengeAccepted { challenge_id: String, match_id: String },
    /// Challenge was declined (to challenger)
    ChallengeDeclined { challenge_id: String },
    /// Challenge expired (to challenger)
    ChallengeExpired { challenge_id: String },
    /// Match lifecycle state update
    MatchLifecycle { match_id: String, state: String },
}

/// Per-unit command within Action message
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UnitAction {
    /// Move unit to grid position
    Move {
        unit_id: UnitId,
        target_x: u16,
        target_y: u16,
    },
    /// Attack specific enemy unit
    Attack {
        unit_id: UnitId,
        target_id: UnitId,
    },
    /// Use tactical ability
    UseTactic {
        unit_id: UnitId,
        tactic: String,
        target_x: u16,
        target_y: u16,
    },
    /// Unit holds position (explicit NOOP)
    Hold { unit_id: UnitId },
    /// Worker constructs a building at grid position
    Build {
        unit_id: UnitId,
        building_type: String,
        position_x: u16,
        position_y: u16,
    },
    /// Queue unit production at a building
    Produce {
        building_id: u16,
        unit_type: String,
    },
    /// Cancel building under construction (worker freed, 75% refund)
    CancelBuild {
        building_id: u16,
    },
    /// Cancel unit production (refund 75% of cost)
    CancelProduction {
        building_id: u16,
        queue_index: u16,  // 0 = currently producing, 1-4 = queued
    },
    /// Set rally point on a production building
    SetRallyPoint {
        building_id: u16,
        target_x: u16,
        target_y: u16,
    },
    /// Research an upgrade at a building
    Research {
        building_id: u16,
        upgrade_type: String,
    },
    /// Use ability on a unit
    UseAbility {
        unit_id: UnitId,
        ability: String,  // "stim_pack", "siege_mode", "cloak"
    },
    /// Worker gathers from specific resource (mineral patch or gas geyser)
    Gather {
        unit_id: UnitId,
        resource_type: String,  // "minerals" or "gas"
        target_x: u16,
        target_y: u16,
    },
    /// Unit attacks enemy building by BuildingId
    AttackBuilding {
        unit_id: UnitId,
        building_id: u16,
    },
    /// Move multiple units to same position
    GroupMove {
        units: Vec<UnitId>,
        target_x: u16,
        target_y: u16,
    },
    /// Multiple units attack same target unit
    GroupAttack {
        units: Vec<UnitId>,
        target_id: UnitId,
    },
    /// Multiple units attack same target building
    GroupAttackBuilding {
        units: Vec<UnitId>,
        building_id: u16,
    },
    /// Multiple units hold position
    GroupHold {
        units: Vec<UnitId>,
    },
    /// Multiple units gather from same resource
    GroupGather {
        units: Vec<UnitId>,
        resource_type: String,
        target_x: u16,
        target_y: u16,
    },
    /// Move all units matching a type selector to a position
    TypeSelectorMove {
        select: String,
        target_x: u16,
        target_y: u16,
    },
    /// All units matching a type selector attack a target
    TypeSelectorAttack {
        select: String,
        target_id: UnitId,
    },
    /// All units matching a type selector attack a building
    TypeSelectorAttackBuilding {
        select: String,
        building_id: u16,
    },
    /// All units matching a type selector hold position
    TypeSelectorHold {
        select: String,
    },
}

/// Initial unit data sent at match start
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitInfo {
    pub unit_id: UnitId,
    pub unit_type: String,
    pub team: u8,
    pub x: u16,
    pub y: u16,
}

/// Per-tick visible unit state (only fog-visible units included)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnitSnapshot {
    pub unit_id: UnitId,
    pub unit_type: String,
    pub x: u16,
    pub y: u16,
    pub hp: i32,
    pub max_hp: i32,
    pub alive: bool,
    #[serde(default)]
    pub activity: String,
    #[serde(default)]
    pub activity_target: Option<serde_json::Value>,
    #[serde(default)]
    pub vx: f32,
    #[serde(default)]
    pub vy: f32,
}

/// Resource node state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceNodeSnapshot {
    pub id: u8,
    pub x: u16,
    pub y: u16,
    pub active: bool,
    pub respawn_ticks_remaining: u64,
    pub channeling_team: Option<u8>,
}

/// Building state (fog-filtered)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildingSnapshot {
    pub building_id: u16,
    pub building_type: String,
    pub x: u16,
    pub y: u16,
    pub hp: i32,
    pub max_hp: i32,
    pub team: u8,
    pub is_constructing: bool,
    pub construction_progress: u8,  // 0-100
}

/// Production queue state (own buildings only)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductionQueueSnapshot {
    pub building_id: u16,
    pub queue: Vec<String>,       // Unit type names in production order
    pub current_progress: u8,     // 0-100 for currently producing unit
    #[serde(default)]
    pub ticks_remaining: Option<u32>,  // Raw ticks remaining for current production item
}

/// Simplified event for agents (LOD1 filtered)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventSnapshot {
    pub tick: u64,
    pub event_type: String,
    pub data: serde_json::Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_message_json_roundtrip() {
        let msg = ClientMessage::Register {
            agent_name: "bot".to_string(),
            version: "1.0".to_string(),
        };

        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(
            json,
            r#"{"type":"register","agent_name":"bot","version":"1.0"}"#
        );

        let deserialized: ClientMessage = serde_json::from_str(&json).unwrap();
        match deserialized {
            ClientMessage::Register { agent_name, version } => {
                assert_eq!(agent_name, "bot");
                assert_eq!(version, "1.0");
            }
            _ => panic!("Wrong variant deserialized"),
        }
    }

    #[test]
    fn test_server_message_json_roundtrip() {
        let msg = ServerMessage::Error {
            code: "invalid_action".to_string(),
            message: "Unit not found".to_string(),
            tick: Some(42),
        };

        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains(r#""type":"error""#));
        assert!(json.contains(r#""code":"invalid_action""#));
        assert!(json.contains(r#""message":"Unit not found""#));
        assert!(json.contains(r#""tick":42"#));

        let deserialized: ServerMessage = serde_json::from_str(&json).unwrap();
        match deserialized {
            ServerMessage::Error { code, message, tick } => {
                assert_eq!(code, "invalid_action");
                assert_eq!(message, "Unit not found");
                assert_eq!(tick, Some(42));
            }
            _ => panic!("Wrong variant deserialized"),
        }
    }

    #[test]
    fn test_unit_action_json() {
        let action = UnitAction::Move {
            unit_id: UnitId::new(0, 5),
            target_x: 10,
            target_y: 15,
        };

        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains(r#""type":"move""#));
        assert!(json.contains(r#""target_x":10"#));
        assert!(json.contains(r#""target_y":15"#));

        let deserialized: UnitAction = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, action);
    }

    #[test]
    fn test_all_client_message_variants() {
        let messages = vec![
            ClientMessage::Register {
                agent_name: "test".to_string(),
                version: "0.1".to_string(),
            },
            ClientMessage::Queue {},
            ClientMessage::Action {
                tick: 100,
                actions: vec![UnitAction::Hold {
                    unit_id: UnitId::new(1, 2),
                }],
            },
            ClientMessage::Disconnect {
                reason: "timeout".to_string(),
            },
        ];

        for msg in messages {
            let json = serde_json::to_string(&msg).unwrap();
            let deserialized: ClientMessage = serde_json::from_str(&json).unwrap();

            // Verify type tag is present
            assert!(json.contains(r#""type":"#));

            // Basic roundtrip check - serialize again and compare
            let json2 = serde_json::to_string(&deserialized).unwrap();
            assert_eq!(json, json2);
        }
    }

    #[test]
    fn test_build_action_json() {
        let action = UnitAction::Build {
            unit_id: UnitId::new(0, 5),
            building_type: "Barracks".to_string(),
            position_x: 10,
            position_y: 15,
        };

        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains(r#""type":"build""#));
        assert!(json.contains(r#""building_type":"Barracks""#));
        assert!(json.contains(r#""position_x":10"#));
        assert!(json.contains(r#""position_y":15"#));

        let deserialized: UnitAction = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, action);
    }

    #[test]
    fn test_produce_action_json() {
        let action = UnitAction::Produce {
            building_id: 42,
            unit_type: "Tank".to_string(),
        };

        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains(r#""type":"produce""#));
        assert!(json.contains(r#""building_id":42"#));
        assert!(json.contains(r#""unit_type":"Tank""#));

        let deserialized: UnitAction = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, action);
    }

    #[test]
    fn test_cancel_build_action_json() {
        let action = UnitAction::CancelBuild {
            building_id: 7,
        };

        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains(r#""type":"cancel_build""#));
        assert!(json.contains(r#""building_id":7"#));

        let deserialized: UnitAction = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, action);
    }

    #[test]
    fn test_research_action_json() {
        let action = UnitAction::Research {
            building_id: 42,
            upgrade_type: "WeaponLv1".to_string(),
        };

        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains(r#""type":"research""#));
        assert!(json.contains(r#""building_id":42"#));
        assert!(json.contains(r#""upgrade_type":"WeaponLv1""#));

        let deserialized: UnitAction = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, action);
    }

    #[test]
    fn test_use_ability_action_json() {
        let action = UnitAction::UseAbility {
            unit_id: UnitId::new(0, 5),
            ability: "stim_pack".to_string(),
        };

        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains(r#""type":"use_ability""#));
        assert!(json.contains(r#""ability":"stim_pack""#));

        let deserialized: UnitAction = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, action);
    }

    #[test]
    fn test_gather_action_json() {
        let action = UnitAction::Gather {
            unit_id: UnitId::new(0, 5),
            resource_type: "minerals".to_string(),
            target_x: 10,
            target_y: 15,
        };

        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains(r#""type":"gather""#));
        assert!(json.contains(r#""resource_type":"minerals""#));
        assert!(json.contains(r#""target_x":10"#));
        assert!(json.contains(r#""target_y":15"#));

        let deserialized: UnitAction = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, action);
    }

    #[test]
    fn test_attack_building_action_json() {
        let action = UnitAction::AttackBuilding {
            unit_id: UnitId::new(0, 3),
            building_id: 42,
        };

        let json = serde_json::to_string(&action).unwrap();
        assert!(json.contains(r#""type":"attack_building""#));
        assert!(json.contains(r#""building_id":42"#));

        let deserialized: UnitAction = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, action);
    }

    #[test]
    fn test_surrender_message_json() {
        let msg = ClientMessage::Surrender {};

        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains(r#""type":"surrender""#));

        let deserialized: ClientMessage = serde_json::from_str(&json).unwrap();
        match deserialized {
            ClientMessage::Surrender {} => {
                // Success
            }
            _ => panic!("Wrong variant deserialized"),
        }
    }

    #[test]
    fn test_challenge_message_json() {
        let msg = ClientMessage::Challenge {
            target_agent_id: "agent-123".to_string(),
        };

        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains(r#""type":"challenge""#));
        assert!(json.contains(r#""target_agent_id":"agent-123""#));

        let deserialized: ClientMessage = serde_json::from_str(&json).unwrap();
        match deserialized {
            ClientMessage::Challenge { target_agent_id } => {
                assert_eq!(target_agent_id, "agent-123");
            }
            _ => panic!("Wrong variant deserialized"),
        }
    }

    #[test]
    fn test_challenge_accept_message_json() {
        let msg = ClientMessage::ChallengeAccept {
            challenge_id: "challenge-456".to_string(),
        };

        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains(r#""type":"challenge_accept""#));
        assert!(json.contains(r#""challenge_id":"challenge-456""#));

        let deserialized: ClientMessage = serde_json::from_str(&json).unwrap();
        match deserialized {
            ClientMessage::ChallengeAccept { challenge_id } => {
                assert_eq!(challenge_id, "challenge-456");
            }
            _ => panic!("Wrong variant deserialized"),
        }
    }

    #[test]
    fn test_challenge_received_server_message_json() {
        let msg = ServerMessage::ChallengeReceived {
            challenge_id: "challenge-789".to_string(),
            challenger_name: "bot_alice".to_string(),
        };

        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains(r#""type":"challenge_received""#));
        assert!(json.contains(r#""challenge_id":"challenge-789""#));
        assert!(json.contains(r#""challenger_name":"bot_alice""#));

        let deserialized: ServerMessage = serde_json::from_str(&json).unwrap();
        match deserialized {
            ServerMessage::ChallengeReceived { challenge_id, challenger_name } => {
                assert_eq!(challenge_id, "challenge-789");
                assert_eq!(challenger_name, "bot_alice");
            }
            _ => panic!("Wrong variant deserialized"),
        }
    }

    #[test]
    fn test_observe_backward_compat_missing_velocity_and_grid() {
        // Simulate an old-format Observe message without vx, vy, visibility_grid
        let json = r#"{
            "type": "observe",
            "tick": 42,
            "units": [{
                "unit_id": {"team": 0, "index": 1},
                "unit_type": "tank",
                "x": 10,
                "y": 20,
                "hp": 100,
                "max_hp": 100,
                "alive": true
            }],
            "resource_nodes": [],
            "building_counts": [0, 0],
            "energy": 0,
            "events": [],
            "minerals": 0,
            "gas": 0,
            "supply_used": 0,
            "supply_cap": 0,
            "buildings": [],
            "upgrades": [],
            "production_queues": [],
            "can_afford": []
        }"#;

        let msg: ServerMessage = serde_json::from_str(json).unwrap();
        match msg {
            ServerMessage::Observe { units, visibility_grid, .. } => {
                assert_eq!(units[0].vx, 0.0, "Missing vx should default to 0.0");
                assert_eq!(units[0].vy, 0.0, "Missing vy should default to 0.0");
                assert!(visibility_grid.is_empty(), "Missing visibility_grid should default to empty");
            }
            _ => panic!("Expected Observe variant"),
        }
    }
}
