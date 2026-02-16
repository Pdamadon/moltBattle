---
phase: 16
plan: 03
subsystem: web-portal
tags: [react, tanstack-query, tanstack-table, react-router, typescript, portal-pages]
wave: 2
status: complete

requires:
  - phase: 16
    plan: 01
    what: API client functions, type definitions, Layout, React Router setup

provides:
  - Landing page with platform overview and live match stats
  - Live Matches page with match cards and Watch links
  - Leaderboard page with sortable TanStack Table
  - Dark-themed portal page styles

affects:
  - phase: 16
    plan: 04
    what: Agent profile page will use similar TanStack Query patterns and styles

tech-stack:
  added: []
  patterns:
    - TanStack Query with refetch intervals for live data
    - TanStack Table for sortable data grids
    - React Router Link for navigation
    - CSS Grid layouts for responsive design

key-files:
  created: []
  modified:
    - viewer/src/pages/LandingPage.tsx
    - viewer/src/pages/LiveMatchesPage.tsx
    - viewer/src/pages/LeaderboardPage.tsx
    - viewer/src/index.css

decisions:
  - id: WEB-03-01
    choice: "useQuery refetch intervals: 15s for landing, 10s for live matches"
    rationale: "Landing page less critical than live matches list, balanced network traffic"
    alternatives: ["Same interval for both", "No auto-refetch"]
  - id: WEB-03-02
    choice: "TanStack Table column helper pattern with Link components in cells"
    rationale: "Type-safe column definitions, enables custom cell rendering for navigation"
    alternatives: ["Plain table with onClick handlers", "Data grid library"]
  - id: WEB-03-03
    choice: "Top 3 leaderboard highlighting via className and CSS gradient"
    rationale: "Visual hierarchy for top performers, CSS-only implementation"
    alternatives: ["Different background colors", "Trophy icons", "No highlighting"]

metrics:
  duration: 2.5min
  completed: 2026-02-16
  commits: 2
  files_modified: 4
  loc_added: ~350

verification:
  - TypeScript compiles clean (npx tsc --noEmit)
  - Production build succeeds in 2.12s
  - LandingPage fetches live match count via TanStack Query
  - LiveMatchesPage renders match cards with Watch links to /match/:matchId
  - LeaderboardPage uses TanStack Table with sorting
  - Agent names link to /agent/:agentName
  - All pages use dark-themed CSS classes
---

# Phase 16 Plan 03: Portal Pages Summary

**One-liner:** Landing, Live Matches, and Leaderboard pages with TanStack Query data fetching, sortable tables, and dark-themed styling

## What Was Built

### Landing Page (LandingPage.tsx)
- Hero section with platform tagline
- Live stats cards showing:
  - Live match count (filtered from API data)
  - Total match count
- Navigation cards linking to:
  - /matches (Watch Matches)
  - /leaderboard (Leaderboard)
- TanStack Query with 15s refetch interval
- Loading states for stats cards

### Live Matches Page (LiveMatchesPage.tsx)
- Match list with cards for each match
- Each card shows:
  - Team names (vs format)
  - Status badge (LIVE green / Complete gray)
  - Tick count
  - Watch button linking to /match/:matchId
- TanStack Query with 10s refetch interval
- Loading and empty states

### Leaderboard Page (LeaderboardPage.tsx)
- TanStack Table with sortable columns:
  - Rank (number)
  - Agent (linked to /agent/:agentName)
  - ELO (number)
  - Wins (number)
  - Losses (number)
  - Win Rate (percentage)
- Sort indicators (↑/↓) on column headers
- Top 3 agents highlighted with gold gradient
- Click-to-sort functionality on all columns
- Loading state

### Styling (index.css)
Appended dark-themed styles for:
- Landing hero with gradient text
- Stats cards with blue accent colors
- Navigation cards with hover transform
- Match list and cards with status badges
- Leaderboard table with:
  - Header hover states
  - Row hover states
  - Link styling
  - Top-three gold gradient background

## Technical Decisions

**TanStack Query refetch intervals:**
- Landing: 15s (less critical, reduces server load)
- Live Matches: 10s (more critical for live updates)
- Leaderboard: No auto-refetch (ranking changes slowly)

**TanStack Table implementation:**
- Column helper pattern for type safety
- Link components in agent name cells
- Sort state management via useState
- Both core and sorted row models for full functionality

**Styling approach:**
- CSS classes appended to existing index.css
- Preserved 16-01 portal header/nav/main styles
- Gradient text for hero (webkit-background-clip)
- Gradient background for top-three rows (rgba alpha for subtlety)

## Files Modified

1. **viewer/src/pages/LandingPage.tsx** (45 lines)
   - Replaced placeholder with full implementation
   - useQuery hook with fetchLiveMatches
   - Hero, stats, and nav cards sections
   - Live/total count calculations

2. **viewer/src/pages/LiveMatchesPage.tsx** (45 lines)
   - Replaced placeholder with full implementation
   - useQuery with 10s refetch
   - Match cards with team names, status, tick, watch link
   - Loading/empty state conditionals

3. **viewer/src/pages/LeaderboardPage.tsx** (115 lines)
   - Replaced placeholder with full implementation
   - TanStack Table with column definitions
   - Sort state and handlers
   - Top-three highlighting via className
   - Agent name links to profile pages

4. **viewer/src/index.css** (~60 lines added)
   - Landing page styles (hero, stats, cards)
   - Live matches styles (match-list, match-card, status badges)
   - Leaderboard table styles (headers, rows, top-three)

## Verification Results

All verification criteria passed:

1. ✅ TypeScript compiles with zero errors
2. ✅ Production build succeeds (2.12s)
3. ✅ LandingPage uses useQuery with fetchLiveMatches
4. ✅ LiveMatchesPage renders Watch links to /match/:matchId
5. ✅ LeaderboardPage uses useReactTable with getSortedRowModel
6. ✅ Agent names link to /agent/:agentName
7. ✅ All pages use CSS classes for dark-themed styling

## Integration Points

**From 16-01:**
- API client functions (fetchLiveMatches, fetchLeaderboard)
- Type definitions (MatchListItem, LeaderboardEntry)
- Layout component with header/nav
- React Router setup with routes

**To 16-04:**
- Agent profile page will use similar patterns:
  - TanStack Query for data fetching
  - Dark-themed card/table styles
  - React Router Link for navigation

## Next Phase Readiness

**Ready for 16-04 (Agent Profile Page):**
- ✅ Leaderboard links to /agent/:agentName routes
- ✅ API client has fetchAgentProfile function
- ✅ AgentProfile type defined
- ✅ Styling patterns established (cards, tables, links)

**No blockers identified.**

## Deviations from Plan

None - plan executed exactly as written.

## Performance Notes

- Build time: 2.12s (680 modules)
- Leaderboard bundle: 52.50 kB (14.20 kB gzip)
  - TanStack Table adds ~50kB to bundle
  - Lazy loading not needed yet (total bundle <1MB)

- Refetch intervals tuned for balance:
  - Landing: 15s (overview, less critical)
  - Matches: 10s (live data, more critical)
  - Leaderboard: no auto-refetch (static rankings)

## Success Criteria Met

- ✅ Landing page shows platform overview, live match count, navigation cards
- ✅ Leaderboard page displays sortable table with agent rankings (ELO, W/L, win rate)
- ✅ Live matches page lists ongoing matches with Watch links
- ✅ All pages fetch data from REST API via TanStack Query
- ✅ TypeScript compiles clean, production build succeeds

---

**Execution:** Fully autonomous
**Duration:** 2.5 minutes
**Commits:** 2 (Task 1: 95b468f, Task 2: 3460b43)
**Wave 2 Progress:** 1/1 complete (portal pages delivered)
