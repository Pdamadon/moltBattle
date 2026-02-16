import { LineChart, Line, XAxis, YAxis, CartesianGrid, Tooltip, ResponsiveContainer } from 'recharts';
import type { EloHistoryPoint } from '../types/api';

interface EloChartProps {
  history: EloHistoryPoint[];
}

export default function EloChart({ history }: EloChartProps) {
  return (
    <ResponsiveContainer width="100%" height={300}>
      <LineChart data={history} margin={{ top: 5, right: 20, bottom: 5, left: 0 }}>
        <CartesianGrid strokeDasharray="3 3" stroke="#4a5568" />
        <XAxis
          dataKey="date"
          stroke="#a0aec0"
          style={{ fontSize: '0.75rem' }}
        />
        <YAxis
          stroke="#a0aec0"
          style={{ fontSize: '0.75rem' }}
        />
        <Tooltip
          contentStyle={{
            background: '#2d3748',
            border: '1px solid #4a5568',
            borderRadius: '0.25rem',
            color: '#e2e8f0',
          }}
          labelStyle={{ color: '#a0aec0' }}
        />
        <Line
          type="monotone"
          dataKey="elo"
          stroke="#63b3ed"
          strokeWidth={2}
          dot={{ fill: '#63b3ed', r: 3 }}
          activeDot={{ r: 5 }}
        />
      </LineChart>
    </ResponsiveContainer>
  );
}
