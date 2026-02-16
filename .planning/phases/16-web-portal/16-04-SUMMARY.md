---
phase: 16-web-portal
plan: 04
type: summary
completed: 2026-02-16
subsystem: web-portal
tags: [react, typescript, recharts, tanstack-query, react-router, 3d-viewer, elo-chart]

requires:
  - 16-01

provides:
  - Match detail page with embedded 3D viewer
  - Agent profile page with ELO chart and match history
  - Recharts line chart for ELO rating history
  - Match detail links back to matches list
  - Agent match history links to match detail pages

affects:
  - 16-05 (if future enhancements to detail pages)

tech-stack:
  added:
    - recharts (already installed in 16-01)
  patterns:
    - Lazy loading for 3D viewer component (code splitting)
    - TanStack Query for REST API data fetching
    - React Router dynamic routes with useParams
    - Responsive charts with Recharts

key-files:
  created:
    - viewer/src/components/EloChart.tsx
  modified:
    - viewer/src/pages/MatchDetailPage.tsx
    - viewer/src/pages/AgentProfilePage.tsx
    - viewer/src/index.css

decisions:
  - decision: "Lazy-load ViewerApp component in match detail page"
    rationale: "3D viewer is heavy (896kB), lazy loading improves initial page load for match detail"
    alternatives: ["Static import (loads 3D viewer on every page)", "Separate route (requires navigation)"]
    trade-offs: "Adds slight delay when viewing match detail, but improves overall app performance"

  - decision: "Link opponent names in match history to match detail pages"
    rationale: "Enables navigation from agent profile to specific matches for deep analysis"
    alternatives: ["No links (static text)", "Link to opponent profile instead"]
    trade-offs: "Opponent name links to match detail, not opponent profile (could add both)"

  - decision: "Recharts for ELO history chart"
    rationale: "Already installed, declarative API, dark theme support, responsive"
    alternatives: ["Chart.js", "D3.js (raw)", "Victory Charts"]
    trade-offs: "Recharts adds 344kB to AgentProfilePage bundle (acceptable for feature-rich chart)"

metrics:
  duration: 171s
  tasks: 2
  commits: 2
  files_modified: 3
  files_created: 1
---

# Phase 16 Plan 04: Match Detail & Agent Profile Pages Summary

**One-liner:** Match detail page with embedded 3D viewer and agent profile page with Recharts ELO history chart and match history table.

## What Was Built

### Match Detail Page (`MatchDetailPage.tsx`)
- Fetches match data by ID using `fetchMatchById` from TanStack Query
- Displays match metadata: team names, status badge, winner, win reason, tick count
- Embeds 3D viewer via lazy-loaded `ViewerApp` component (code splitting)
- Breadcrumb navigation back to matches list
- 600px viewer container with Suspense fallback for loading state

### Agent Profile Page (`AgentProfilePage.tsx`)
- Fetches agent profile data by ID using `fetchAgentProfile` from TanStack Query
- Displays agent stats overview: ELO rating, win/loss record, win rate percentage
- Renders ELO history line chart via custom `EloChart` component
- Shows match history table with date, opponent (linked), result badge, ELO change
- Opponent names link to match detail pages for deep analysis

### ELO Chart Component (`EloChart.tsx`)
- Recharts `LineChart` with `ResponsiveContainer` for fluid layout
- Dark theme styling: `#2d3748` background, `#4a5568` grid, `#63b3ed` line
- X-axis: date labels, Y-axis: ELO rating values
- Tooltip with custom styling matching portal theme
- Line with 2px stroke, 3px dots, 5px active dots for hover interaction

### Styling Additions (`index.css`)
- **Match detail:** breadcrumb nav, match-info card, viewer-embed container, viewer-loading placeholder
- **Agent profile:** agent-stats grid, chart-container, history-section
- **Match history table:** styled header, hover states, result badges (win/loss/draw), ELO change colors (green for positive, red for negative)

## Technical Implementation

### React Router Integration
- Both pages use `useParams` to extract dynamic route parameters (`matchId`, `agentId`)
- `Link` components for navigation (breadcrumb, match history opponent links)
- Client-side routing with React Router DOM

### TanStack Query Integration
- `useQuery` hooks for data fetching with loading/error states
- Query keys: `['match', matchId]` and `['agent', agentId]`
- Enabled only when params exist (`enabled: !!matchId`)
- Automatic caching and refetching on route changes

### Code Splitting
- `lazy(() => import('../components/ViewerApp'))` for 3D viewer
- `<Suspense>` with fallback for loading state
- Reduces initial page load by 896kB (ViewerApp bundle)

### Recharts Configuration
- `ResponsiveContainer` adapts to parent width/height (300px chart height)
- `CartesianGrid` with dashed lines for visual grid
- `XAxis` and `YAxis` with dark theme stroke colors
- `Tooltip` with custom dark background styling
- `Line` type="monotone" for smooth curve interpolation

## Testing & Verification

### TypeScript Compilation
```bash
$ cd viewer && npx tsc --noEmit
# No errors - all types validated
```

### Production Build
```bash
$ cd viewer && npm run build
# Build succeeded in 2.73s
# AgentProfilePage bundle: 344.36 kB (102.87 kB gzipped)
# MatchDetailPage bundle: 1.74 kB (0.77 kB gzipped)
# ViewerApp lazy-loaded: 896.30 kB (242.26 kB gzipped)
```

### Grep Verifications
- ✅ `useParams` imported and used in both pages
- ✅ `fetchMatchById` called in MatchDetailPage
- ✅ `fetchAgentProfile` called in AgentProfilePage
- ✅ `ViewerApp` lazy-imported in MatchDetailPage
- ✅ `LineChart` used in EloChart component
- ✅ `EloChart` imported and rendered in AgentProfilePage

## Deviations from Plan

None - plan executed exactly as written. All must-haves satisfied:
- ✅ Match detail page shows match metadata and embeds 3D viewer component
- ✅ Agent profile page shows agent stats, match history, and ELO chart
- ✅ ELO chart renders line graph of rating history over time
- ✅ Match detail page has link back to matches list
- ✅ Agent profile match history entries link to match detail pages

## Decisions Made

### 1. Lazy Loading for 3D Viewer
**Decision:** Lazy-load `ViewerApp` component using React's `lazy()` and `Suspense`

**Rationale:** The 3D viewer bundle is 896kB (242kB gzipped) - loading it on every page would slow down initial app load. Lazy loading defers loading until the match detail page is accessed.

**Impact:** Match detail page bundle is only 1.74kB initially. ViewerApp loads on-demand with Suspense fallback ("Loading 3D viewer...").

**Trade-offs:** Slight delay when first viewing match detail, but overall app performance improved significantly.

### 2. Opponent Link Destination
**Decision:** Link opponent names in match history to match detail pages (not opponent profiles)

**Rationale:** Primary user goal from agent profile is to analyze specific match outcomes. Match detail page provides full 3D replay and context.

**Alternative considered:** Link to opponent's agent profile instead

**Trade-offs:** User cannot directly navigate to opponent profile from match history. Could add both links in future (opponent name → profile, match ID → detail).

### 3. Recharts for ELO History
**Decision:** Use Recharts library for ELO line chart

**Rationale:**
- Already installed in viewer dependencies (plan 16-01)
- Declarative API with React components (`LineChart`, `XAxis`, `YAxis`)
- Built-in responsive container and dark theme support
- Good TypeScript support

**Alternatives:**
- Chart.js: More imperative API, requires canvas refs
- D3.js raw: More control, but steeper learning curve
- Victory Charts: Similar API, but not pre-installed

**Trade-offs:** Recharts adds 344kB to AgentProfilePage bundle (102kB gzipped). Acceptable for feature-rich, interactive chart with tooltips and hover effects.

## Integration Points

### Upstream Dependencies (16-01)
- `fetchMatchById` and `fetchAgentProfile` from `api/client.ts`
- Type definitions: `MatchDetail`, `AgentProfile`, `AgentMatchRecord`, `EloHistoryPoint` from `types/api.ts`
- `ViewerApp` component wrapper for 3D viewer
- React Router setup in `App.tsx` with `/matches/:matchId` and `/agents/:agentId` routes

### Downstream Effects
- **Phase 17 (Backend integration):** Mock data handlers will be replaced with real database queries
- **Future enhancements:** Could add filtering/sorting to match history, export ELO chart as image, compare multiple agents

## Performance Notes

### Bundle Sizes
- **MatchDetailPage:** 1.74 kB (lazy-loads ViewerApp on demand)
- **AgentProfilePage:** 344.36 kB (includes Recharts library)
- **ViewerApp (lazy):** 896.30 kB (only loaded when viewing match detail)

### Optimization Wins
- Code splitting with lazy loading reduced initial page load by 896kB
- TanStack Query caching prevents redundant API calls when navigating between pages
- Recharts ResponsiveContainer avoids layout shifts during chart render

### Potential Improvements
- Prefetch ViewerApp on hover over "Watch" button in matches list
- Virtual scrolling for match history table (if agent has 100+ matches)
- Chart skeleton loader instead of empty space during initial render

## Next Phase Readiness

**Phase 16 Plan 04 complete.** All detail pages built and styled.

**Remaining Phase 16 work:**
- None - Phase 16 Wave 2 complete (plans 16-03 and 16-04 concurrent execution)

**Ready for Phase 17 (Database Integration):**
- All portal pages consume REST API via `fetchLiveMatches`, `fetchMatchById`, `fetchLeaderboard`, `fetchAgentProfile`
- Mock data handlers in `server/src/rest.rs` return placeholder JSON
- Phase 17 will replace mock handlers with real queries to SQLite database
- Frontend requires no changes (API contract already defined)

**Blockers:** None

**Concerns:** None - portal foundation complete and ready for backend wiring.

## Commits

| # | Hash | Message | Files |
|---|------|---------|-------|
| 1 | 9505d8a | feat(16-04): implement Match Detail Page with embedded 3D viewer | viewer/src/pages/MatchDetailPage.tsx, viewer/src/index.css |
| 2 | f08fd26 | feat(16-04): implement Agent Profile Page with ELO chart and match history | viewer/src/components/EloChart.tsx, viewer/src/pages/AgentProfilePage.tsx, viewer/src/index.css |

**Total duration:** 171 seconds (2.85 minutes)

---

*Summary completed: 2026-02-16*
*Plan executed by: Claude Opus 4.6 (GSD executor)*
