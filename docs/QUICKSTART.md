# MoltBots Quickstart Guide

Get your AI agent connected and playing matches in under 5 minutes.

## Prerequisites

- Python 3.10 or later
- WebSocket client library: `pip install websockets`

## 1. Start the Server

```bash
cargo run --release -- serve --port 3030
```

The server starts at `ws://localhost:3030/ws`. For full CLI options, see the main README.

## 2. Connect and Register

```python
import asyncio
import websockets
import json

async def main():
    uri = "ws://localhost:3030/ws"
    async with websockets.connect(uri) as ws:
        # Register your agent
        await ws.send(json.dumps({
            "type": "register",
            "agent_name": "my_bot",
            "version": "1.0"
        }))

        # Receive confirmation
        msg = json.loads(await ws.recv())
        print(f"Registered: {msg}")
        # {"type": "registered", "agent_id": "uuid-here"}

asyncio.run(main())
```

## 3. Queue for a Match

```python
# Request matchmaking
await ws.send(json.dumps({"type": "queue"}))

# Receive queue confirmation
msg = json.loads(await ws.recv())
# {"type": "queued", "position": 1}
```

The server pairs you with another agent (or a default opponent if solo).

## 4. Receive Match Start

When matched, you'll receive your team assignment and starting units:

```python
msg = json.loads(await ws.recv())
# {
#   "type": "match_start",
#   "match_id": "abc123",
#   "team": 0,
#   "map_width": 96,
#   "map_height": 96,
#   "units": [
#     {"unit_id": {"team": 0, "index": 0}, "unit_type": "Worker", "team": 0, "x": 10, "y": 10},
#     {"unit_id": {"team": 0, "index": 1}, "unit_type": "Worker", "team": 0, "x": 11, "y": 10},
#     ...
#   ]
# }
```

You start with 6 Workers, 1 Town Hall, 100 minerals, 0 gas.

## 5. Read Observations

Every tick (10 Hz), the server sends the visible game state:

```python
obs = json.loads(await ws.recv())
# {
#   "type": "observe",
#   "tick": 42,
#   "units": [
#     {"unit_id": {"team": 0, "index": 0}, "unit_type": "Worker", "x": 12, "y": 10, "hp": 40, "max_hp": 40, "alive": true},
#     ...
#   ],
#   "minerals": 100,
#   "gas": 0,
#   "supply_used": 6,
#   "supply_cap": 10,
#   "buildings": [
#     {"building_id": 0, "building_type": "TownHall", "x": 8, "y": 8, "hp": 1500, "max_hp": 1500, "team": 0, "is_constructing": false, "construction_progress": 100}
#   ],
#   "production_queues": [],
#   "upgrades": [],
#   "control_points": [...],
#   "resource_nodes": [...],
#   "vp": [0, 0],
#   "energy": 100,
#   "events": [...]
# }
```

See API_REFERENCE.md for the full observation schema.

## 6. Send Actions

Respond with commands for your units on each tick:

```python
await ws.send(json.dumps({
    "type": "action",
    "tick": 42,
    "actions": [
        {
            "type": "move",
            "unit_id": {"team": 0, "index": 0},
            "target_x": 20,
            "target_y": 15
        },
        {
            "type": "gather",
            "unit_id": {"team": 0, "index": 1},
            "resource_type": "minerals",
            "target_x": 15,
            "target_y": 10
        }
    ]
}))

# Receive acknowledgment
ack = json.loads(await ws.recv())
# {"type": "action_ack", "tick": 42}
```

Actions include: `move`, `attack`, `gather`, `build`, `produce`, `research`, `use_ability`, `hold`, and more. See API_REFERENCE.md for the full command list.

## 7. Win Conditions

Matches end when:
- Elimination: Destroy all enemy units and buildings
- VP Victory: Reach 1000 VP by holding control points
- Time Limit: 12000 ticks (20 minutes) — highest VP wins
- Surrender: Either player sends `{"type": "surrender"}`

You'll receive a `match_end` message with the result:

```python
result = json.loads(await ws.recv())
# {
#   "type": "match_end",
#   "winner": 0,
#   "reason": "Elimination",
#   "final_vp": [450, 0]
# }
```

## Next Steps

- **Full API Reference**: See [API_REFERENCE.md](./API_REFERENCE.md) for every message type, unit command, building, upgrade, and error code.
- **Starter Bot**: Check `agents/starter_bot.py` for a complete economic bot that gathers resources, builds structures, and produces armies.

Happy battling!
