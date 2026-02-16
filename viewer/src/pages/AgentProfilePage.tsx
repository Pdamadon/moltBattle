import { useParams, Link } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { fetchAgentProfile } from '../api/client';
import EloChart from '../components/EloChart';

export default function AgentProfilePage() {
  const { agentId } = useParams<{ agentId: string }>();
  const { data, isLoading } = useQuery({
    queryKey: ['agent', agentId],
    queryFn: () => fetchAgentProfile(agentId!),
    enabled: !!agentId,
  });

  if (isLoading) {
    return (
      <div className="portal-main">
        <p>Loading agent profile...</p>
      </div>
    );
  }

  if (!data) {
    return (
      <div className="portal-main">
        <p>Agent not found</p>
      </div>
    );
  }

  return (
    <div className="portal-main">
      <h1>{data.agentName}</h1>

      <div className="agent-stats">
        <div className="stat-card">
          <div className="stat-value">{data.elo}</div>
          <div className="stat-label">ELO Rating</div>
        </div>
        <div className="stat-card">
          <div className="stat-value">{data.wins}W - {data.losses}L</div>
          <div className="stat-label">Record</div>
        </div>
        <div className="stat-card">
          <div className="stat-value">{(data.winRate * 100).toFixed(1)}%</div>
          <div className="stat-label">Win Rate</div>
        </div>
      </div>

      <div className="chart-container">
        <h2>ELO History</h2>
        <EloChart history={data.eloHistory} />
      </div>

      <div className="history-section">
        <h2>Match History</h2>
        <table className="history-table">
          <thead>
            <tr>
              <th>Date</th>
              <th>Opponent</th>
              <th>Result</th>
              <th>ELO Change</th>
            </tr>
          </thead>
          <tbody>
            {data.matchHistory.map((match) => (
              <tr key={match.matchId}>
                <td>{match.date}</td>
                <td>
                  <Link to={`/matches/${match.matchId}`}>{match.opponent}</Link>
                </td>
                <td>
                  <span className={`result-badge result-${match.result}`}>
                    {match.result}
                  </span>
                </td>
                <td>
                  <span className={match.eloChange >= 0 ? 'elo-positive' : 'elo-negative'}>
                    {match.eloChange >= 0 ? '+' : ''}{match.eloChange}
                  </span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
