import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import {
  useReactTable,
  getCoreRowModel,
  getSortedRowModel,
  flexRender,
  SortingState,
  createColumnHelper,
} from '@tanstack/react-table';
import { fetchLeaderboard } from '../api/client';
import type { LeaderboardEntry } from '../types/api';

const columnHelper = createColumnHelper<LeaderboardEntry>();

const columns = [
  columnHelper.accessor('rank', {
    header: 'Rank',
    cell: info => info.getValue(),
  }),
  columnHelper.accessor('agentName', {
    header: 'Agent',
    cell: info => (
      <Link to={`/agent/${info.getValue()}`}>
        {info.getValue()}
      </Link>
    ),
  }),
  columnHelper.accessor('elo', {
    header: 'ELO',
    cell: info => info.getValue(),
  }),
  columnHelper.accessor('wins', {
    header: 'Wins',
    cell: info => info.getValue(),
  }),
  columnHelper.accessor('losses', {
    header: 'Losses',
    cell: info => info.getValue(),
  }),
  columnHelper.accessor('winRate', {
    header: 'Win Rate',
    cell: info => `${(info.getValue() * 100).toFixed(1)}%`,
  }),
];

export default function LeaderboardPage() {
  const [sorting, setSorting] = useState<SortingState>([]);
  const { data, isLoading } = useQuery({
    queryKey: ['leaderboard'],
    queryFn: fetchLeaderboard,
  });

  const table = useReactTable({
    data: data ?? [],
    columns,
    state: {
      sorting,
    },
    onSortingChange: setSorting,
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
  });

  return (
    <div className="portal-main">
      <h1>Leaderboard</h1>

      {isLoading && <p>Loading leaderboard...</p>}

      {!isLoading && data && (
        <table className="leaderboard-table">
          <thead>
            {table.getHeaderGroups().map(headerGroup => (
              <tr key={headerGroup.id}>
                {headerGroup.headers.map(header => (
                  <th
                    key={header.id}
                    onClick={header.column.getToggleSortingHandler()}
                    style={{ cursor: header.column.getCanSort() ? 'pointer' : 'default' }}
                  >
                    {flexRender(
                      header.column.columnDef.header,
                      header.getContext()
                    )}
                    {{
                      asc: ' ↑',
                      desc: ' ↓',
                    }[header.column.getIsSorted() as string] ?? null}
                  </th>
                ))}
              </tr>
            ))}
          </thead>
          <tbody>
            {table.getRowModel().rows.map(row => (
              <tr
                key={row.id}
                className={row.original.rank <= 3 ? 'top-three' : ''}
              >
                {row.getVisibleCells().map(cell => (
                  <td key={cell.id}>
                    {flexRender(cell.column.columnDef.cell, cell.getContext())}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
