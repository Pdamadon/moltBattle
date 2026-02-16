---
phase: 16-web-portal
verified: 2026-02-16T06:12:29Z
status: gaps_found
score: 16/17 must-haves verified
gaps:
  - truth: "Agent profile match history entries link to match detail pages"
    status: failed
    reason: "Agent profile links to /matches/:matchId but route is /match/:matchId (singular)"
    artifacts:
      - path: "viewer/src/pages/AgentProfilePage.tsx"
        issue: "Line 70 uses /matches/${matchId} instead of /match/${matchId}"
    missing:
      - "Fix Link path from /matches/${match.matchId} to /match/${match.matchId}"
---

# Phase 16: Web Portal Verification Report

**Phase Goal:** Web portal provides match browsing, leaderboards, and agent profiles
**Verified:** 2026-02-16T06:12:29Z
**Status:** gaps_found
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | React Router renders different pages at different URL paths | ✓ VERIFIED | `App.tsx` has createBrowserRouter with 5 routes: /, /leaderboard, /matches, /match/:matchId, /agent/:agentId |
| 2 | TanStack Query provider wraps all routes | ✓ VERIFIED | `App.tsx` wraps RouterProvider with QueryClientProvider at line 64-66 |
| 3 | Navigation bar links to all portal pages | ✓ VERIFIED | `Layout.tsx` has Links to /, /matches, /leaderboard at lines 9-13 |
| 4 | API client functions exist for matches, leaderboard, and agent endpoints | ✓ VERIFIED | `api/client.ts` exports fetchLiveMatches, fetchMatchById, fetchLeaderboard, fetchAgentProfile |
| 5 | GET /api/matches returns JSON array of match stubs | ✓ VERIFIED | `routes/matches.rs` get_matches() returns mock array of MatchListItem |
| 6 | GET /api/leaderboard returns JSON array of agent rankings | ✓ VERIFIED | `routes/leaderboard.rs` get_leaderboard() returns mock array of LeaderboardEntry |
| 7 | GET /api/agents/:id returns JSON agent profile with mock data | ✓ VERIFIED | `routes/agents.rs` get_agent_profile() returns AgentProfile with match history and ELO history |
| 8 | GET /api/matches/:id returns JSON match detail with mock data | ✓ VERIFIED | `routes/matches.rs` get_match_by_id() returns MatchDetail with winner, winReason, replayAvailable |
| 9 | Non-API routes serve index.html for SPA fallback | ✓ VERIFIED | `main.rs` has fallback_service with ServeDir and not_found_service to index.html |
| 10 | Landing page displays platform overview text and live match count from API | ✓ VERIFIED | `LandingPage.tsx` shows "AI agents compete..." and live count from useQuery |
| 11 | Leaderboard page displays sortable table of agent rankings with ELO, wins, losses | ✓ VERIFIED | `LeaderboardPage.tsx` uses TanStack Table with sorting state and clickable headers |
| 12 | Live matches page lists ongoing matches with Watch links to /match/:matchId | ✓ VERIFIED | `LiveMatchesPage.tsx` maps matches with Link to /match/${match.id} at line 35 |
| 13 | Match detail page shows match metadata and embeds 3D viewer component | ✓ VERIFIED | `MatchDetailPage.tsx` displays team names, status, winner and embeds lazy-loaded ViewerApp |
| 14 | Agent profile page shows agent stats, match history, and ELO chart | ✓ VERIFIED | `AgentProfilePage.tsx` shows stats cards, EloChart component, and match history table |
| 15 | ELO chart renders line graph of rating history over time | ✓ VERIFIED | `EloChart.tsx` uses Recharts LineChart with date/elo data |
| 16 | Match detail page has link back to matches list | ✓ VERIFIED | `MatchDetailPage.tsx` has Link to /matches at line 35 |
| 17 | Agent profile match history entries link to match detail pages | ✗ FAILED | Links to /matches/:matchId instead of /match/:matchId (wrong route) |

**Score:** 16/17 truths verified (94%)

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `viewer/src/App.tsx` | Router with 5 routes | ✓ VERIFIED | 68 lines, has createBrowserRouter with all 5 portal routes + /viewer route |
| `viewer/src/main.tsx` | RouterProvider rendering | ✓ VERIFIED | 10 lines, renders App with RouterProvider |
| `viewer/src/types/api.ts` | TypeScript interfaces | ✓ VERIFIED | 50 lines, exports MatchListItem, MatchDetail, LeaderboardEntry, AgentProfile, etc. |
| `viewer/src/api/client.ts` | Fetch wrappers | ✓ VERIFIED | 35 lines, exports all 4 fetch functions with error handling |
| `viewer/src/components/Layout.tsx` | Shared navigation | ✓ VERIFIED | 23 lines, has nav Links and Outlet for routes |
| `viewer/src/pages/LandingPage.tsx` | Landing with stats | ✓ VERIFIED | 45 lines, useQuery for live matches, displays counts |
| `viewer/src/pages/LeaderboardPage.tsx` | Sortable table | ✓ VERIFIED | 114 lines, TanStack Table with sorting state and handlers |
| `viewer/src/pages/LiveMatchesPage.tsx` | Match list with Watch links | ✓ VERIFIED | 44 lines, maps matches with Link to /match/${id} |
| `viewer/src/pages/MatchDetailPage.tsx` | Match detail with viewer | ⚠️ PARTIAL | 67 lines, embeds ViewerApp but doesn't check replayAvailable |
| `viewer/src/pages/AgentProfilePage.tsx` | Agent profile with chart | ⚠️ PARTIAL | 89 lines, has all sections but wrong Link path in match history |
| `viewer/src/components/EloChart.tsx` | Recharts line graph | ✓ VERIFIED | 42 lines, complete LineChart with styling |
| `src/server/mod.rs` | Routes module export | ✓ VERIFIED | Exports routes module |
| `src/server/routes/mod.rs` | REST route modules | ✓ VERIFIED | Exports matches, leaderboard, agents |
| `src/server/routes/matches.rs` | Match endpoints | ✓ VERIFIED | 73 lines, get_matches and get_match_by_id with mock data |
| `src/server/routes/leaderboard.rs` | Leaderboard endpoint | ✓ VERIFIED | 60 lines, get_leaderboard with 5 mock entries |
| `src/server/routes/agents.rs` | Agent endpoint | ✓ VERIFIED | 92 lines, get_agent_profile with history and ELO data |
| `src/main.rs` | REST routes + ServeDir | ✓ VERIFIED | Has all 4 API routes and fallback_service with SPA support |

**Status:** 15 VERIFIED, 2 PARTIAL (AgentProfilePage has wrong route path, MatchDetailPage doesn't check replay availability)

### Key Link Verification

| From | To | Via | Status | Details |
|------|-----|-----|--------|---------|
| main.tsx | App.tsx | RouterProvider | ✓ WIRED | main.tsx imports and renders App component |
| App.tsx | Layout.tsx | Router children | ✓ WIRED | All portal routes wrapped in Layout element |
| App.tsx | TanStack Query | QueryClientProvider | ✓ WIRED | QueryClientProvider wraps RouterProvider with queryClient |
| LandingPage.tsx | /api/matches | useQuery + fetchLiveMatches | ✓ WIRED | Calls API, filters by status, displays count |
| LeaderboardPage.tsx | /api/leaderboard | useQuery + fetchLeaderboard | ✓ WIRED | Calls API, feeds data to TanStack Table |
| LiveMatchesPage.tsx | /api/matches | useQuery + fetchLiveMatches | ✓ WIRED | Calls API, maps to match cards |
| LiveMatchesPage.tsx | MatchDetailPage | Link to /match/:id | ✓ WIRED | Watch button links correctly |
| LeaderboardPage.tsx | AgentProfilePage | Link to /agent/:id | ✓ WIRED | Agent name links correctly |
| MatchDetailPage.tsx | /api/matches/:id | useQuery + fetchMatchById | ✓ WIRED | Fetches match detail by ID from params |
| MatchDetailPage.tsx | ViewerApp | lazy import | ✓ WIRED | Lazy loads and embeds in Suspense |
| MatchDetailPage.tsx | LiveMatchesPage | Back link | ✓ WIRED | Breadcrumb links to /matches |
| AgentProfilePage.tsx | /api/agents/:id | useQuery + fetchAgentProfile | ✓ WIRED | Fetches profile by ID from params |
| AgentProfilePage.tsx | EloChart | Component import | ✓ WIRED | Imports and renders with eloHistory data |
| AgentProfilePage.tsx | MatchDetailPage | Link in history | ✗ NOT_WIRED | Links to /matches/:id instead of /match/:id |
| main.rs | routes modules | axum .route() | ✓ WIRED | All 4 API routes registered |
| main.rs | viewer/dist | ServeDir fallback | ✓ WIRED | Serves static files with SPA fallback |

**Status:** 15 WIRED, 1 NOT_WIRED (agent profile match history link uses wrong path)

### Requirements Coverage

| Requirement | Status | Blocking Issue |
|-------------|--------|----------------|
| PORTAL-01: Landing page with live match count | ✓ SATISFIED | None |
| PORTAL-02: Leaderboard with sortable rankings | ✓ SATISFIED | None |
| PORTAL-03: Live matches page with Watch links | ✓ SATISFIED | None |
| PORTAL-04: Match detail with embedded 3D viewer | ✓ SATISFIED | None |
| PORTAL-05: Agent profile with ELO chart and match history | ⚠️ PARTIAL | Match history links to wrong route path |

**Score:** 4.5/5 requirements satisfied

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| viewer/src/pages/AgentProfilePage.tsx | 70 | Wrong route path | 🛑 Blocker | Match history links will 404 |

**Summary:** One blocker found - incorrect route path breaks navigation from agent profile to match detail.

### Human Verification Required

None needed for automated verification. However, recommended manual testing:

#### 1. Visual Layout Test

**Test:** Load each page and verify visual appearance
**Expected:** Clean layout, readable text, proper spacing
**Why human:** Visual aesthetics can't be verified programmatically

#### 2. Sorting Interaction Test

**Test:** Click leaderboard column headers to sort
**Expected:** Table rows reorder, sort indicator arrows appear
**Why human:** Interactive behavior verification

#### 3. Navigation Flow Test

**Test:** Navigate through the full user journey: Landing → Matches → Match Detail → Back, Landing → Leaderboard → Agent Profile
**Expected:** All links work, back button works, no broken routes
**Why human:** Full integration testing with browser

#### 4. 3D Viewer Embedding Test

**Test:** Open a match detail page, verify 3D viewer loads and renders
**Expected:** ViewerApp component loads without errors, displays 3D scene
**Why human:** WebGL rendering verification

### Gaps Summary

**One gap found blocking goal achievement:**

The agent profile page has a routing bug where match history entries link to `/matches/:matchId` instead of `/match/:matchId` (singular). This causes 404 errors when users click on match history items to view match details.

**Root cause:** Line 70 of `AgentProfilePage.tsx` uses the wrong route path.

**Fix required:** Change `Link to={'/matches/${match.matchId}'}` to `Link to={'/match/${match.matchId}'}` to match the router configuration in `App.tsx` which defines the route as `/match/:matchId`.

This is a simple one-line fix that will restore full navigation functionality from agent profiles to match detail pages.

All other portal functionality is verified and working correctly:
- Router with all 5 pages configured ✓
- TanStack Query data fetching ✓
- API endpoints returning mock data ✓
- Navigation between pages ✓
- Sortable leaderboard table ✓
- Live match count display ✓
- ELO history chart ✓
- 3D viewer embedding ✓

---

_Verified: 2026-02-16T06:12:29Z_
_Verifier: Claude (gsd-verifier)_
