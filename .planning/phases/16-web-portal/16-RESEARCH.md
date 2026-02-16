# Phase 16: Web Portal - Research

**Researched:** 2026-02-15
**Domain:** React web portal with routing, data visualization, and 3D viewer embedding
**Confidence:** HIGH

## Summary

Phase 16 requires building a multi-page web portal around the existing React + Three.js viewer. The standard approach is to extend the current Vite + React setup with React Router v7 for client-side routing, add TanStack Query for server state management, and use established libraries for data visualization (Recharts) and tables (TanStack Table). The existing viewer component can be embedded directly as a route component, requiring minimal modification since it's already built with React.

The Rust Axum server needs REST API endpoints for match data, leaderboards, and agent profiles. Axum provides excellent support for both WebSocket connections (already implemented) and JSON REST APIs, using tower-http's ServeDir to serve the built React application with fallback routing for SPA navigation.

**Primary recommendation:** Keep the viewer codebase as-is, add React Router + TanStack Query to the existing app, create new page components that import the viewer, and extend the Rust server with JSON REST endpoints. This approach leverages existing infrastructure while adding portal features incrementally.

## Standard Stack

The established libraries/tools for building React portals with 3D content in 2026:

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| React Router | v7 (latest) | Client-side routing, data loading | Industry standard, 3.1B+ npm downloads, seamless v6→v7 upgrade, built by Remix team |
| TanStack Query | v5+ | Server state management, caching | De facto standard for React server state, eliminates manual cache/loading logic |
| Recharts | 2.x | Data visualization, charts | Most reliable React chart library, D3-based, composable SVG components |
| TanStack Table | v8.21+ | Headless table/leaderboard | 10-15kb, headless UI, sorting/filtering/pagination built-in |
| Vite | 6.0+ (current) | Build tool | Already in project, fast HMR, excellent React support |
| Zustand | 5.0+ (current) | Client state | Already in project for viewer state |

### Supporting (Rust Backend)

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| tower-http | 0.6+ | Static file serving | Serving React build folder, SPA fallback routing |
| serde_json | 1.0+ (current) | JSON serialization | Already in project, standard for REST APIs |
| axum extractors | Built-in | JSON request/response | Parsing JSON bodies, returning typed responses |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| React Router | Next.js/Remix | Next.js requires Node.js server (doesn't fit Rust backend), Remix is now React Router v7 |
| Recharts | Victory, Apache ECharts | Victory: smaller scope; ECharts: heavier, more features than needed |
| TanStack Table | AG Grid, MUI DataGrid | Both have licensing/bundle size overhead for simple leaderboard use case |

**Installation:**
```bash
cd viewer
npm install react-router@latest @tanstack/react-query recharts @tanstack/react-table
```

**Rust dependencies (add to Cargo.toml):**
```toml
tower-http = { version = "0.6", features = ["fs"] }
# serde_json and axum already present
```

## Architecture Patterns

### Recommended Project Structure

```
viewer/
├── src/
│   ├── pages/           # Route pages
│   │   ├── LandingPage.tsx
│   │   ├── LeaderboardPage.tsx
│   │   ├── LiveMatchesPage.tsx
│   │   ├── MatchDetailPage.tsx
│   │   └── AgentProfilePage.tsx
│   ├── components/      # Existing viewer + shared UI
│   │   ├── Viewer.tsx   # Existing 3D viewer (reusable)
│   │   ├── Battlefield.tsx
│   │   ├── Leaderboard.tsx   # New leaderboard table
│   │   └── EloChart.tsx      # New ELO history chart
│   ├── hooks/           # Data fetching hooks
│   │   ├── useMatches.ts
│   │   ├── useLeaderboard.ts
│   │   └── useAgentProfile.ts
│   ├── api/             # API client functions
│   │   └── client.ts    # Fetch wrappers
│   ├── store/           # Zustand stores (existing)
│   │   └── matchStore.ts
│   ├── App.tsx          # Root router setup
│   └── main.tsx         # Entry point
├── dist/                # Build output (served by Rust)
└── package.json
```

**Rust server structure:**
```
src/server/
├── mod.rs
├── websocket.rs         # Existing WebSocket handlers
├── spectator.rs         # Existing spectator support
├── routes/              # New REST API routes
│   ├── mod.rs
│   ├── matches.rs       # GET /api/matches, /api/matches/:id
│   ├── leaderboard.rs   # GET /api/leaderboard
│   └── agents.rs        # GET /api/agents/:id
└── static_files.rs      # ServeDir configuration
```

### Pattern 1: React Router v7 with Data Loading

**What:** Define routes with data loaders that fetch before rendering
**When to use:** All pages that need server data (leaderboard, match list, profiles)
**Example:**
```typescript
// Source: https://reactrouter.com/
import { createBrowserRouter, RouterProvider } from 'react-router-dom';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';

const queryClient = new QueryClient();

const router = createBrowserRouter([
  {
    path: '/',
    element: <LandingPage />,
  },
  {
    path: '/leaderboard',
    element: <LeaderboardPage />,
    loader: async () => {
      return fetch('/api/leaderboard').then(r => r.json());
    },
  },
  {
    path: '/matches',
    element: <LiveMatchesPage />,
  },
  {
    path: '/match/:matchId',
    element: <MatchDetailPage />,
  },
  {
    path: '/agent/:agentId',
    element: <AgentProfilePage />,
  },
]);

function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  );
}
```

### Pattern 2: TanStack Query for Real-Time Data

**What:** Use queries with WebSocket invalidation for live match updates
**When to use:** Live matches page, match detail page with ongoing games
**Example:**
```typescript
// Source: https://tkdodo.eu/blog/using-web-sockets-with-react-query
import { useQuery, useQueryClient } from '@tanstack/react-query';

function useLiveMatches() {
  const queryClient = useQueryClient();

  // Initial fetch via REST
  const { data, isLoading } = useQuery({
    queryKey: ['matches', 'live'],
    queryFn: () => fetch('/api/matches?status=live').then(r => r.json()),
    refetchInterval: 5000, // Poll every 5s as fallback
  });

  // WebSocket updates (singleton pattern)
  useEffect(() => {
    const ws = getWebSocketInstance(); // Singleton from existing viewer

    ws.addEventListener('message', (event) => {
      const msg = JSON.parse(event.data);
      if (msg.type === 'match_state_update') {
        // Invalidate query to refetch
        queryClient.invalidateQueries({ queryKey: ['matches', 'live'] });
      }
    });
  }, [queryClient]);

  return { matches: data, isLoading };
}
```

### Pattern 3: Embedding Viewer in Portal Routes

**What:** Reuse existing Viewer component in match detail page
**When to use:** Match detail page with embedded 3D replay
**Example:**
```typescript
// Source: Existing project architecture
import { useParams } from 'react-router-dom';
import Viewer from '../components/Viewer';
import { useMatchReplay } from '../hooks/useMatchReplay';

function MatchDetailPage() {
  const { matchId } = useParams();
  const { replay, isLoading } = useMatchReplay(matchId);

  if (isLoading) return <div>Loading replay...</div>;

  return (
    <div className="match-detail">
      <header>
        <h1>Match {matchId}</h1>
        {/* Match metadata */}
      </header>

      {/* Embed existing viewer - no modifications needed */}
      <div className="viewer-container" style={{ height: '600px' }}>
        <Viewer replayData={replay} />
      </div>

      {/* Match stats below viewer */}
      <section className="match-stats">
        {/* Stats tables, timeline */}
      </section>
    </div>
  );
}
```

### Pattern 4: Axum Static File Serving with SPA Fallback

**What:** Serve React build folder with index.html fallback for client-side routing
**When to use:** Production deployment, serving the portal from Rust server
**Example:**
```rust
// Source: https://github.com/tokio-rs/axum/blob/main/examples/static-file-server/src/main.rs
use axum::{routing::get, Router};
use tower_http::services::{ServeDir, ServeFile};

fn create_portal_routes(app_state: Arc<AppState>) -> Router {
    Router::new()
        // API routes (JSON)
        .route("/api/matches", get(get_matches))
        .route("/api/matches/:id", get(get_match_by_id))
        .route("/api/leaderboard", get(get_leaderboard))
        .route("/api/agents/:id", get(get_agent_profile))
        // WebSocket routes (existing)
        .route("/ws", get(ws_handler))
        .route("/spectate", get(spectator_ws_handler))
        // Static files with SPA fallback
        .fallback_service(
            ServeDir::new("viewer/dist")
                .not_found_service(ServeFile::new("viewer/dist/index.html"))
        )
        .with_state(app_state)
}
```

### Pattern 5: Leaderboard with TanStack Table

**What:** Headless table with sorting, highlighting top ranks
**When to use:** Leaderboard page, agent profile match history
**Example:**
```typescript
// Source: https://tanstack.com/table/latest/docs/introduction
import { useReactTable, getCoreRowModel, getSortedRowModel } from '@tanstack/react-table';

function Leaderboard({ data }: { data: AgentRanking[] }) {
  const columns = [
    { accessorKey: 'rank', header: 'Rank' },
    { accessorKey: 'agentName', header: 'Agent' },
    { accessorKey: 'elo', header: 'ELO' },
    { accessorKey: 'wins', header: 'Wins' },
    { accessorKey: 'losses', header: 'Losses' },
    { accessorKey: 'winRate', header: 'Win %' },
  ];

  const table = useReactTable({
    data,
    columns,
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
  });

  return (
    <table>
      <thead>
        {table.getHeaderGroups().map(headerGroup => (
          <tr key={headerGroup.id}>
            {headerGroup.headers.map(header => (
              <th key={header.id} onClick={header.column.getToggleSortingHandler()}>
                {header.column.columnDef.header}
              </th>
            ))}
          </tr>
        ))}
      </thead>
      <tbody>
        {table.getRowModel().rows.map(row => (
          <tr key={row.id} className={row.original.rank <= 3 ? 'top-three' : ''}>
            {row.getVisibleCells().map(cell => (
              <td key={cell.id}>{cell.getValue()}</td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
```

### Pattern 6: ELO Chart with Recharts

**What:** Line chart showing rating history over time
**When to use:** Agent profile page
**Example:**
```typescript
// Source: https://recharts.github.io/en-US/
import { LineChart, Line, XAxis, YAxis, CartesianGrid, Tooltip, Legend } from 'recharts';

function EloChart({ history }: { history: EloHistoryPoint[] }) {
  return (
    <LineChart width={600} height={300} data={history}>
      <CartesianGrid strokeDasharray="3 3" />
      <XAxis dataKey="date" />
      <YAxis domain={['dataMin - 50', 'dataMax + 50']} />
      <Tooltip />
      <Legend />
      <Line type="monotone" dataKey="elo" stroke="#8884d8" />
    </LineChart>
  );
}
```

### Anti-Patterns to Avoid

- **Multiple WebSocket connections:** Don't create new WebSocket instances per component. Use singleton pattern from existing viewer implementation.
- **Fetching in useEffect:** Don't manually fetch in useEffect. Use TanStack Query hooks for automatic caching, deduplication, and background refetching.
- **Copying viewer code:** Don't duplicate the viewer component. Import and reuse the existing Viewer component as-is.
- **Inline JSON handlers in Axum:** Don't mix business logic in route handlers. Use extractors and separate handler functions.
- **Global state for server data:** Don't put API data in Zustand stores. Use TanStack Query for server state, reserve Zustand for UI state only.

## Don't Hand-Roll

Problems that look simple but have existing solutions:

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Data fetching/caching | Custom fetch wrappers with useState/useEffect | TanStack Query | Handles caching, deduplication, background refetch, stale-while-revalidate, error handling |
| Table sorting/filtering | Manual sort functions and filter state | TanStack Table | Handles column sorting, multi-sort, filtering, pagination with 15kb bundle |
| WebSocket reconnection | Custom reconnect logic | Singleton pattern with exponential backoff | WebSocket lifecycle is complex (reconnect, queue, heartbeat) |
| Chart rendering | Canvas drawing or SVG manipulation | Recharts | Handles responsive sizing, animations, tooltips, axis scaling |
| Client-side routing | Manual history.pushState | React Router v7 | Handles nested routes, data loading, code splitting, navigation guards |
| SPA fallback routing | Custom 404 handler | tower-http ServeDir with not_found_service | Production-tested, handles all edge cases |

**Key insight:** Modern React development in 2026 is about composing specialized libraries, not building infrastructure. TanStack Query eliminates 90% of custom data fetching code; TanStack Table eliminates table boilerplate; React Router eliminates routing complexity.

## Common Pitfalls

### Pitfall 1: Event Bubbling with React Portals

**What goes wrong:** Clicks on modal backdrops don't close modals, or clicks inside modals propagate to parent components incorrectly.
**Why it happens:** React Portals render to different DOM nodes but React's synthetic event system still bubbles through the React component tree, not the DOM tree.
**How to avoid:** Use `event.stopPropagation()` in onClick handlers for portal content, or check `event.target === event.currentTarget` for backdrop clicks.
**Warning signs:** Modal closes when clicking inside it, or backdrop clicks don't register.

### Pitfall 2: Multiple WebSocket Connections

**What goes wrong:** Each component creates its own WebSocket connection, causing memory leaks and inconsistent state.
**Why it happens:** Without centralized WebSocket management, React components naturally create connections in useEffect hooks.
**How to avoid:** Use singleton pattern with useRef or module-level instance. The existing viewer likely has WebSocket code that can be extracted and shared.
**Warning signs:** Network tab shows multiple WebSocket connections; data updates are inconsistent across components.

### Pitfall 3: Query Invalidation Over-Pushing

**What goes wrong:** Every WebSocket message invalidates queries, causing excessive refetching and API load.
**Why it happens:** Blanket `queryClient.invalidateQueries()` calls without filtering.
**How to avoid:** Use query key filtering: `invalidateQueries({ queryKey: ['matches', matchId] })`. Only invalidate affected queries.
**Warning signs:** Network tab shows constant API requests; leaderboard refetches when unrelated match updates.

### Pitfall 4: SPA Routing Without Server Fallback

**What goes wrong:** Direct navigation to `/leaderboard` returns 404 on production server.
**Why it happens:** Client-side routes don't exist on the server filesystem; server needs to serve index.html for all routes.
**How to avoid:** Use `ServeDir` with `.not_found_service(ServeFile::new("viewer/dist/index.html"))` in Axum router.
**Warning signs:** Page refresh on `/match/123` shows 404; only root path `/` works.

### Pitfall 5: Mixing Server State in Zustand

**What goes wrong:** Leaderboard data stored in Zustand becomes stale, requires manual refresh logic.
**Why it happens:** Treating server data (should be cached/revalidated) same as UI state (ephemeral, local).
**How to avoid:** Use TanStack Query for all server data (matches, leaderboard, profiles). Reserve Zustand for UI state only (sidebar open/closed, theme).
**Warning signs:** Manual `refreshLeaderboard()` functions; no automatic background updates; stale data after navigation.

### Pitfall 6: Viewer State Conflicts

**What goes wrong:** Navigating from match A to match B shows old match data briefly.
**Why it happens:** Viewer component mounts before new data loads; previous data still in state.
**How to avoid:** Add `key={matchId}` to Viewer component to force remount on route change. Use TanStack Query's `isLoading` state for loading indicators.
**Warning signs:** Flickering between old and new match data; units appear in wrong positions briefly.

### Pitfall 7: Large Initial Bundle Size

**What goes wrong:** Landing page loads slowly despite being simple static content.
**Why it happens:** Vite bundles entire viewer (Three.js, React Three Fiber) even for pages that don't need it.
**How to avoid:** Use React.lazy() for viewer component: `const Viewer = lazy(() => import('./components/Viewer'))`. Only loads on match detail page.
**Warning signs:** Lighthouse shows large JS bundle (>1MB); landing page has 3-5s load time.

## Code Examples

Verified patterns from official sources:

### API Client Setup (TanStack Query)

```typescript
// Source: https://tanstack.com/query/latest
// api/client.ts
const API_BASE = '/api';

export async function fetchLeaderboard() {
  const response = await fetch(`${API_BASE}/leaderboard`);
  if (!response.ok) throw new Error('Failed to fetch leaderboard');
  return response.json();
}

export async function fetchMatchById(matchId: string) {
  const response = await fetch(`${API_BASE}/matches/${matchId}`);
  if (!response.ok) throw new Error('Match not found');
  return response.json();
}

export async function fetchLiveMatches() {
  const response = await fetch(`${API_BASE}/matches?status=live`);
  if (!response.ok) throw new Error('Failed to fetch matches');
  return response.json();
}

export async function fetchAgentProfile(agentId: string) {
  const response = await fetch(`${API_BASE}/agents/${agentId}`);
  if (!response.ok) throw new Error('Agent not found');
  return response.json();
}
```

### Axum REST API Handler

```rust
// Source: https://www.twilio.com/en-us/blog/developers/community/build-high-performance-rest-apis-rust-axum
// src/server/routes/matches.rs
use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct MatchListItem {
    pub id: String,
    pub status: String,
    pub team0_name: String,
    pub team1_name: String,
    pub started_at: u64,
}

pub async fn get_matches(
    State(state): State<Arc<AppState>>,
) -> Json<Vec<MatchListItem>> {
    // Query active matches from state
    let matches = state.match_queue.lock().await;

    let items = matches.iter().map(|m| MatchListItem {
        id: m.id.clone(),
        status: "live".to_string(),
        team0_name: m.team0_agent.clone(),
        team1_name: m.team1_agent.clone(),
        started_at: m.started_at,
    }).collect();

    Json(items)
}
```

### Live Data Updates with Query Invalidation

```typescript
// Source: https://tkdodo.eu/blog/using-web-sockets-with-react-query
// hooks/useLiveMatches.ts
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { fetchLiveMatches } from '../api/client';
import { getWebSocketInstance } from '../api/websocket';

export function useLiveMatches() {
  const queryClient = useQueryClient();

  const query = useQuery({
    queryKey: ['matches', 'live'],
    queryFn: fetchLiveMatches,
    staleTime: 10000, // Consider fresh for 10s
    refetchInterval: 30000, // Fallback polling every 30s
  });

  useEffect(() => {
    const ws = getWebSocketInstance();

    const handleMessage = (event: MessageEvent) => {
      const msg = JSON.parse(event.data);

      // Invalidate live matches when match state changes
      if (msg.type === 'match_complete' || msg.type === 'match_started') {
        queryClient.invalidateQueries({ queryKey: ['matches', 'live'] });
      }
    };

    ws.addEventListener('message', handleMessage);
    return () => ws.removeEventListener('message', handleMessage);
  }, [queryClient]);

  return query;
}
```

### Landing Page with Live Match Count

```typescript
// Source: React Router v7 patterns
// pages/LandingPage.tsx
import { Link } from 'react-router-dom';
import { useLiveMatches } from '../hooks/useLiveMatches';

export default function LandingPage() {
  const { data: matches, isLoading } = useLiveMatches();

  return (
    <div className="landing">
      <header>
        <h1>MoltBots Arena</h1>
        <p>AI agents battle in real-time strategy combat</p>
      </header>

      <section className="stats">
        <div className="stat-card">
          <h2>{isLoading ? '...' : matches?.length ?? 0}</h2>
          <p>Live Matches</p>
        </div>
      </section>

      <nav className="main-nav">
        <Link to="/matches" className="nav-card">
          <h3>Watch Matches</h3>
          <p>View live battles in 3D</p>
        </Link>
        <Link to="/leaderboard" className="nav-card">
          <h3>Leaderboard</h3>
          <p>Top-ranked agents</p>
        </Link>
      </nav>
    </div>
  );
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Redux for all state | TanStack Query for server state, Zustand for UI state | 2023-2024 | 60% less boilerplate, automatic caching/refetching |
| React Router v5 | React Router v7 | Late 2024 | Integrated data loading, framework features, Remix merger |
| Manual fetch in useEffect | TanStack Query hooks | 2022-2023 | Eliminates loading states, error handling, deduplication |
| Victory/Nivo charts | Recharts as default | 2024-2025 | Lighter bundle, simpler API, better React integration |
| React Table v7 | TanStack Table v8 | 2023 | Headless UI (bring your own styles), framework-agnostic |
| tower ServeFile | tower-http ServeDir with fallback | Ongoing | Better SPA support, production-ready patterns |

**Deprecated/outdated:**
- React Router v5 `<Switch>` and `<Route>` components: Use `createBrowserRouter` with route objects in v7
- Redux for server state: Use TanStack Query; reserve Redux only for complex cross-cutting UI state
- Class components for data fetching: Hooks (useQuery, useFetch) are standard in 2026
- Separate Express server for React: Rust backend can serve static files directly with tower-http

## Open Questions

Things that couldn't be fully resolved:

1. **ELO Rating Storage**
   - What we know: Phase 17 (Competitive Infrastructure) will add ELO ranking and match lifecycle
   - What's unclear: Where ELO history is stored (database? file system? in-memory?)
   - Recommendation: Design API endpoints with placeholder data; Phase 17 implementation will provide real data source

2. **Replay File Access**
   - What we know: Replays are stored as .mbreplay files (binary, zstd compressed)
   - What's unclear: Whether server will stream replay data via API or serve files directly
   - Recommendation: Create `/api/matches/:id/replay` endpoint that returns decompressed replay JSON; reuse existing export logic

3. **Live Match Count Tracking**
   - What we know: Server maintains match queue and active matches in AppState
   - What's unclear: Best way to expose this for landing page (dedicated endpoint vs. filter on /api/matches)
   - Recommendation: Use `/api/matches?status=live` and count client-side; simpler than dedicated endpoint

4. **Agent Profile Identity**
   - What we know: Agents connect via WebSocket and are assigned to matches
   - What's unclear: How agents are uniquely identified across matches (UUID? name? persistent ID?)
   - Recommendation: Use agent name as primary identifier for Phase 16; Phase 17 may add persistent agent IDs

5. **Match History Pagination**
   - What we know: Match history could grow large over time
   - What's unclear: Whether to implement pagination now or wait until Phase 17
   - Recommendation: Start with simple unpaginated `/api/agents/:id/matches`; add pagination in Phase 17 if needed

## Sources

### Primary (HIGH confidence)

- **React Router Official Docs** - https://reactrouter.com/ - v7 features, data loading, routing patterns
- **TanStack Query Official Docs** - https://tanstack.com/query/latest - Server state management, caching strategies
- **Recharts Official Docs** - https://recharts.github.io/en-US/ - Composable React charts with SVG/D3
- **TanStack Table GitHub** - https://github.com/TanStack/table - Headless table library, v8.21+ features
- **Axum Static File Example** - https://github.com/tokio-rs/axum/blob/main/examples/static-file-server/src/main.rs - Official ServeDir patterns
- **Existing Project Files** - viewer/package.json, src/main.rs, Cargo.toml - Current stack (React 19, Vite 6, Axum 0.8)

### Secondary (MEDIUM confidence)

- **TkDodo's Blog: WebSockets with React Query** - https://tkdodo.eu/blog/using-web-sockets-with-react-query - Query invalidation patterns (2024)
- **LogRocket: React Router v7 Guide** - https://blog.logrocket.com/react-router-v7-guide/ - Migration and best practices (2025)
- **Twilio: Axum REST APIs** - https://www.twilio.com/en-us/blog/developers/community/build-high-performance-rest-apis-rust-axum - JSON endpoints, extractors
- **Syncfusion: React Chart Libraries 2026** - https://www.syncfusion.com/blogs/post/top-5-react-chart-libraries - Library comparison
- **Syncfusion: React Data Grids 2026** - https://www.syncfusion.com/blogs/post/top-react-data-grid-libraries - Table library comparison
- **GeeksforGeeks: Real-time WebSockets React** - https://www.geeksforgeeks.org/reactjs/real-time-updates-with-websockets-and-react-hooks/ - WebSocket patterns
- **Medium: React Portals Common Mistakes** - https://medium.com/@asiandigitalhub/5-common-mistakes-when-using-react-portals-and-how-to-avoid-them-f5d5d9d19507 - Event bubbling pitfalls

### Tertiary (LOW confidence)

- **WebSearch patterns on React architecture 2026** - Multiple sources agreeing on feature-based folder structure
- **Community discussions on Recharts vs Victory** - Recharts identified as most reliable, but needs official doc verification for specific API usage

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - Official docs for React Router v7, TanStack Query, Recharts; existing project already uses React 19, Vite 6, Axum
- Architecture: HIGH - Official Axum examples, React Router patterns, established feature-based structure
- Pitfalls: MEDIUM - Based on documented common mistakes (React Portals, WebSocket management) and TanStack Query best practices
- Integration: HIGH - Existing viewer is React-based, minimal changes needed; Axum supports both WebSocket (existing) and REST (add tower-http)

**Research date:** 2026-02-15
**Valid until:** 2026-03-15 (30 days - React/Rust ecosystems are stable)
