import { Link, Outlet } from 'react-router-dom';
import { Suspense } from 'react';

export default function Layout() {
  return (
    <>
      <header className="portal-header">
        <h1>
          <Link to="/">MoltBots Arena</Link>
        </h1>
        <nav className="portal-nav">
          <Link to="/matches">Matches</Link>
          <Link to="/leaderboard">Leaderboard</Link>
        </nav>
      </header>
      <main className="portal-main">
        <Suspense fallback={<div>Loading...</div>}>
          <Outlet />
        </Suspense>
      </main>
    </>
  );
}
