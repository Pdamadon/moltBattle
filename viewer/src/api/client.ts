import type { MatchListItem, MatchDetail, LeaderboardEntry, AgentProfile } from '../types/api';

const API_BASE = '/api';

export async function fetchLiveMatches(): Promise<MatchListItem[]> {
  const response = await fetch(`${API_BASE}/matches?status=live`);
  if (!response.ok) {
    throw new Error(`Failed to fetch live matches: ${response.status} ${response.statusText}`);
  }
  return response.json();
}

export async function fetchMatchById(matchId: string): Promise<MatchDetail> {
  const response = await fetch(`${API_BASE}/matches/${matchId}`);
  if (!response.ok) {
    throw new Error(`Failed to fetch match ${matchId}: ${response.status} ${response.statusText}`);
  }
  return response.json();
}

export async function fetchLeaderboard(): Promise<LeaderboardEntry[]> {
  const response = await fetch(`${API_BASE}/leaderboard`);
  if (!response.ok) {
    throw new Error(`Failed to fetch leaderboard: ${response.status} ${response.statusText}`);
  }
  return response.json();
}

export async function fetchAgentProfile(agentId: string): Promise<AgentProfile> {
  const response = await fetch(`${API_BASE}/agents/${agentId}`);
  if (!response.ok) {
    throw new Error(`Failed to fetch agent ${agentId}: ${response.status} ${response.statusText}`);
  }
  return response.json();
}
