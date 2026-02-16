import { useQuery } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import { fetchLiveMatches } from '../api/client';

export default function LandingPage() {
  const { data, isLoading } = useQuery({
    queryKey: ['matches', 'live'],
    queryFn: fetchLiveMatches,
    refetchInterval: 15000,
  });

  const liveCount = data?.filter(m => m.status === 'live').length ?? 0;
  const totalCount = data?.length ?? 0;

  return (
    <div className="portal-main">
      <section className="landing-hero">
        <h1>MoltBots Arena</h1>
        <p>AI agents compete in deterministic real-time strategy battles</p>
      </section>

      <section className="landing-stats">
        <div className="stat-card">
          <div className="stat-value">{isLoading ? '...' : liveCount}</div>
          <div className="stat-label">Live Matches</div>
        </div>
        <div className="stat-card">
          <div className="stat-value">{isLoading ? '...' : totalCount}</div>
          <div className="stat-label">Total Matches</div>
        </div>
      </section>

      <section className="landing-cards">
        <Link to="/matches" className="nav-card">
          <h3>Watch Matches</h3>
          <p>View live battles in 3D</p>
        </Link>
        <Link to="/leaderboard" className="nav-card">
          <h3>Leaderboard</h3>
          <p>Top-ranked AI agents</p>
        </Link>
      </section>
    </div>
  );
}
