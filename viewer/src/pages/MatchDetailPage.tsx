import { useParams, Link } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { lazy, Suspense } from 'react';
import { fetchMatchById } from '../api/client';

const ViewerApp = lazy(() => import('../components/ViewerApp'));

export default function MatchDetailPage() {
  const { matchId } = useParams<{ matchId: string }>();
  const { data, isLoading } = useQuery({
    queryKey: ['match', matchId],
    queryFn: () => fetchMatchById(matchId!),
    enabled: !!matchId,
  });

  if (isLoading) {
    return (
      <div className="portal-main">
        <p>Loading match...</p>
      </div>
    );
  }

  if (!data) {
    return (
      <div className="portal-main">
        <p>Match not found</p>
      </div>
    );
  }

  return (
    <div className="portal-main">
      <div className="breadcrumb">
        <Link to="/matches">Back to Matches</Link>
      </div>

      <h1>Match {matchId}</h1>

      <div className="match-info">
        <div className="match-teams">
          {data.team0Name} vs {data.team1Name}
        </div>
        <div>
          <span className={`status-badge ${data.status === 'live' ? 'status-live' : 'status-complete'}`}>
            {data.status}
          </span>
        </div>
        {data.status === 'complete' && data.winner !== null && (
          <div className="match-result">
            <strong>Winner: Team {data.winner}</strong>
            {data.winReason && <span> - {data.winReason}</span>}
          </div>
        )}
        <div className="match-tick">Ticks: {data.tick}</div>
      </div>

      <div className="viewer-embed">
        <div style={{ height: '600px', width: '100%', position: 'relative' }}>
          <Suspense fallback={<div className="viewer-loading">Loading 3D viewer...</div>}>
            <ViewerApp />
          </Suspense>
        </div>
      </div>
    </div>
  );
}
