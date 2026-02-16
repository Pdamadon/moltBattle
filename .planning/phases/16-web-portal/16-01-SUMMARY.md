---
phase: 16-web-portal
plan: 01
subsystem: ui
tags: [react-router, tanstack-query, react, typescript, vite]

# Dependency graph
requires:
  - phase: 15-viewer-update
    provides: viewer components and game store for standalone viewer route
provides:
  - React Router with 5 portal routes + standalone viewer route
  - TanStack Query provider with 10s staleTime and 30s refetch
  - API client layer with typed fetch wrappers for REST endpoints
  - TypeScript interfaces for all API response types
  - Shared Layout component with navigation
affects: [16-02, 16-03, 16-04]

# Tech tracking
tech-stack:
  added: [react-router-dom, @tanstack/react-query, recharts, @tanstack/react-table]
  patterns: [lazy route loading, centralized query configuration, API client layer]

key-files:
  created:
    - viewer/src/types/api.ts
    - viewer/src/api/client.ts
    - viewer/src/components/Layout.tsx
    - viewer/src/components/ViewerApp.tsx
    - viewer/src/pages/LandingPage.tsx
    - viewer/src/pages/LeaderboardPage.tsx
    - viewer/src/pages/LiveMatchesPage.tsx
    - viewer/src/pages/MatchDetailPage.tsx
    - viewer/src/pages/AgentProfilePage.tsx
  modified:
    - viewer/src/App.tsx
    - viewer/src/index.css
    - viewer/package.json

key-decisions:
  - "React Router with createBrowserRouter for nested portal routes + standalone /viewer route"
  - "TanStack Query auto-refetch every 30s for live match updates"
  - "Lazy-loaded routes with Suspense for code-splitting"
  - "Existing viewer preserved at /viewer route outside Layout wrapper"

patterns-established:
  - "Portal routes share Layout with navigation, viewer route is standalone"
  - "API client uses typed fetch wrappers returning Promises"
  - "All routes lazy-loaded for optimal bundle splitting"

# Metrics
duration: 2.6min
completed: 2026-02-16
---

# Phase 16 Plan 01: Web Portal Foundation Summary

**React Router with 5 portal routes, TanStack Query provider, API client with typed fetch wrappers, and shared navigation layout**

## Performance

- **Duration:** 2.6 min
- **Started:** 2026-02-16T05:55:22Z
- **Completed:** 2026-02-16T05:57:57Z
- **Tasks:** 2
- **Files modified:** 12

## Accomplishments
- Multi-page web portal with React Router (5 routes: /, /leaderboard, /matches, /match/:matchId, /agent/:agentId)
- Standalone viewer preserved at /viewer route (no Layout wrapper)
- TanStack Query provider configured for auto-refetching every 30s
- API client layer with 4 typed fetch functions targeting REST endpoints
- TypeScript interfaces for 6 API response types (MatchListItem, MatchDetail, LeaderboardEntry, AgentProfile, etc.)
- Shared Layout component with dark theme navigation header

## Task Commits

Each task was committed atomically:

1. **Task 1: Install dependencies and create API types + client** - `c26f4f6` (feat)
2. **Task 2: Set up React Router, TanStack Query, Layout, and portal CSS** - `7f9935e` (feat)

## Files Created/Modified
- `viewer/src/types/api.ts` - 6 TypeScript interfaces for REST API responses
- `viewer/src/api/client.ts` - 4 fetch wrapper functions (fetchLiveMatches, fetchMatchById, fetchLeaderboard, fetchAgentProfile)
- `viewer/src/components/Layout.tsx` - Shared navigation header with links to /, /matches, /leaderboard
- `viewer/src/components/ViewerApp.tsx` - Wrapper preserving existing viewer functionality at /viewer
- `viewer/src/App.tsx` - Browser router with 5 portal routes + /viewer, TanStack Query provider
- `viewer/src/index.css` - Portal CSS (dark theme header, navigation styles)
- `viewer/src/pages/LandingPage.tsx` - Placeholder home page
- `viewer/src/pages/LeaderboardPage.tsx` - Placeholder leaderboard page
- `viewer/src/pages/LiveMatchesPage.tsx` - Placeholder live matches page
- `viewer/src/pages/MatchDetailPage.tsx` - Placeholder match detail page
- `viewer/src/pages/AgentProfilePage.tsx` - Placeholder agent profile page
- `viewer/package.json` - Added react-router-dom, @tanstack/react-query, recharts, @tanstack/react-table

## Decisions Made
- **createBrowserRouter over BrowserRouter**: Enables nested routes and data loading patterns for future features
- **10s staleTime, 30s refetch**: Balances fresh data for live matches with server load
- **Lazy route loading**: All page components lazy-loaded with React.lazy for code-splitting
- **Separate /viewer route**: Standalone viewer outside Layout preserves fullscreen 3D canvas functionality
- **Portal CSS without overflow:hidden**: Portal pages need scrolling (unlike fullscreen viewer)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

Portal foundation complete. Ready for:
- **16-02**: Landing page with live match list and recent results
- **16-03**: Leaderboard page with sortable agent rankings
- **16-04**: Agent profile page with match history and ELO chart

All placeholder pages compile clean. TypeScript types ready for API integration. Query client configured for live data fetching.

---
*Phase: 16-web-portal*
*Completed: 2026-02-16*
