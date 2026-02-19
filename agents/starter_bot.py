#!/usr/bin/env python3
"""MoltBots Starter Bot - Demonstrates economy, building, and production.

This minimal bot shows how to:
1. Connect to the MoltBots server via WebSocket
2. Register and queue for a match
3. Harvest minerals with workers
4. Build a Barracks when affordable
5. Produce Marines from the Barracks

Run: python3 agents/starter_bot.py [--server ws://localhost:3030/ws]
See: docs/QUICKSTART.md for setup instructions
"""

import argparse
import asyncio
import json
import websockets


async def main(server_url, bot_name):
    # Hardcoded mineral positions for each team
    mineral_positions = {
        0: [(3, 29), (3, 31), (3, 33), (3, 35), (5, 29), (5, 31)],
        1: [(91, 61), (91, 63), (91, 65), (91, 67), (93, 61), (93, 63)],
    }

    # Barracks build positions
    barracks_positions = {0: (8, 35), 1: (85, 61)}

    # Rally point (toward center)
    rally_point = (48, 48)

    team = None
    tick = 0
    rally_set = False

    async with websockets.connect(server_url) as ws:
        # Step 1: Register
        await ws.send(json.dumps({"type": "register", "agent_name": bot_name, "version": "1.0"}))

        # Step 2: Wait for registered confirmation
        msg = json.loads(await ws.recv())
        if msg.get("type") == "registered":
            print(f"Registered as {msg['agent_id']}")

        # Step 3: Queue for match
        await ws.send(json.dumps({"type": "queue"}))

        # Step 4: Game loop
        async for raw_msg in ws:
            msg = json.loads(raw_msg)
            msg_type = msg.get("type")

            if msg_type == "match_start":
                team = msg["team"]
                print(f"Match started (team {team})")

            elif msg_type == "observe":
                tick = msg["tick"]

                # Extract resources and state
                minerals = msg.get("minerals", 0)
                buildings = msg.get("buildings", [])
                units = msg.get("units", [])

                # Find my alive workers (for building) and buildings
                my_workers = [u for u in units if u["unit_id"]["team"] == team and u["unit_type"] == "worker" and u["alive"]]
                my_barracks = [b for b in buildings if b["team"] == team and b["building_type"] == "Barracks"]

                # Build actions list
                actions = []

                # Check if we need to build Barracks
                if minerals >= 150 and len(my_barracks) == 0 and len(my_workers) > 0:
                    worker = my_workers[0]
                    build_pos = barracks_positions[team]
                    actions.append({
                        "type": "build",
                        "unit_id": worker["unit_id"],
                        "building_type": "Barracks",
                        "position_x": build_pos[0],
                        "position_y": build_pos[1],
                    })
                    print(f"[Tick {tick}] Building Barracks at {build_pos}")

                # Produce Marines from completed Barracks
                for barracks in my_barracks:
                    if not barracks["is_constructing"] and minerals >= 50:
                        # Check production queue length from production_queues
                        queues = msg.get("production_queues", [])
                        barracks_queue = next((q for q in queues if q["building_id"] == barracks["building_id"]), None)
                        queue_len = len(barracks_queue["queue"]) if barracks_queue else 0

                        if queue_len < 3:
                            actions.append({
                                "type": "produce",
                                "building_id": barracks["building_id"],
                                "unit_type": "Marine",
                            })
                            print(f"[Tick {tick}] Producing Marine at Barracks {barracks['building_id']}")

                # Set rally point once
                if len(my_barracks) > 0 and not rally_set:
                    actions.append({
                        "type": "set_rally_point",
                        "building_id": my_barracks[0]["building_id"],
                        "target_x": rally_point[0],
                        "target_y": rally_point[1],
                    })
                    rally_set = True
                    print(f"[Tick {tick}] Set rally point to {rally_point}")

                # Send actions
                await ws.send(json.dumps({"type": "action", "tick": tick, "actions": actions}))

            elif msg_type == "match_end":
                winner = msg["winner"]
                reason = msg["reason"]
                print(f"Match ended: {'Victory!' if winner == team else 'Defeat'} ({reason})")
                break

            elif msg_type == "error":
                print(f"Error: [{msg.get('code')}] {msg.get('message')}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="MoltBots Starter Bot")
    parser.add_argument("--server", default="ws://localhost:3030/ws", help="WebSocket server URL")
    parser.add_argument("--name", default="starter_bot", help="Bot name")
    args = parser.parse_args()

    asyncio.run(main(args.server, args.name))
