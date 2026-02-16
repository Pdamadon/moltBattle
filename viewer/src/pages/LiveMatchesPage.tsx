import { useQuery } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import { fetchLiveMatches } from '../api/client';

export default function LiveMatchesPage() {
  const { data, isLoading } = useQuery({
    queryKey: ['matches', 'live'],
    queryFn: fetchLiveMatches,
    refetchInterval: 10000,
  });

  return (
    <div className="portal-main">
      <h1>Live Matches</h1>

      {isLoading && <p>Loading matches...</p>}

      {!isLoading && data && data.length === 0 && (
        <p>No matches currently running</p>
      )}

      {!isLoading && data && data.length > 0 && (
        <div className="match-list">
          {data.map(match => (
            <div key={match.id} className="match-card">
              <div className="match-teams">
                {match.team0Name} vs {match.team1Name}
              </div>
              <div className="match-info">
                <span className={`status-badge ${match.status === 'live' ? 'status-live' : 'status-complete'}`}>
                  {match.status === 'live' ? 'LIVE' : 'Complete'}
                </span>
                <span className="match-tick">Tick {match.tick}</span>
              </div>
              <Link to={`/match/${match.id}`} className="watch-btn">
                Watch
              </Link>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
