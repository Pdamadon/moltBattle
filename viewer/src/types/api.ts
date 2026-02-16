// REST API response types

export interface MatchListItem {
  id: string;
  status: "live" | "complete";
  team0Name: string;
  team1Name: string;
  startedAt: number;
  tick: number;
}

export interface MatchDetail extends MatchListItem {
  winner: number | null;
  winReason: string | null;
  replayAvailable: boolean;
}

export interface LeaderboardEntry {
  rank: number;
  agentName: string;
  elo: number;
  wins: number;
  losses: number;
  winRate: number;
}

export interface AgentMatchRecord {
  matchId: string;
  opponent: string;
  result: "win" | "loss" | "draw";
  eloChange: number;
  date: string;
}

export interface EloHistoryPoint {
  date: string;
  elo: number;
}

export interface AgentProfile {
  agentId: string;
  agentName: string;
  elo: number;
  wins: number;
  losses: number;
  winRate: number;
  matchHistory: AgentMatchRecord[];
  eloHistory: EloHistoryPoint[];
}
