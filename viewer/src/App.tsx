import { createBrowserRouter, RouterProvider } from 'react-router-dom';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { lazy, Suspense } from 'react';
import Layout from './components/Layout';

// Lazy load all route components
const LandingPage = lazy(() => import('./pages/LandingPage'));
const LeaderboardPage = lazy(() => import('./pages/LeaderboardPage'));
const LiveMatchesPage = lazy(() => import('./pages/LiveMatchesPage'));
const MatchDetailPage = lazy(() => import('./pages/MatchDetailPage'));
const AgentProfilePage = lazy(() => import('./pages/AgentProfilePage'));
const ViewerApp = lazy(() => import('./components/ViewerApp'));

// Create TanStack Query client with default options
const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 10000,
      refetchInterval: 30000,
    },
  },
});

// Define browser router
const router = createBrowserRouter([
  {
    path: '/',
    element: <Layout />,
    children: [
      {
        index: true,
        element: <LandingPage />,
      },
      {
        path: 'leaderboard',
        element: <LeaderboardPage />,
      },
      {
        path: 'matches',
        element: <LiveMatchesPage />,
      },
      {
        path: 'match/:matchId',
        element: <MatchDetailPage />,
      },
      {
        path: 'agent/:agentId',
        element: <AgentProfilePage />,
      },
    ],
  },
  {
    path: '/viewer',
    element: (
      <Suspense fallback={<div>Loading viewer...</div>}>
        <ViewerApp />
      </Suspense>
    ),
  },
]);

export default function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  );
}
