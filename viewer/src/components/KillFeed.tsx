import { useEventFeedStore, FeedEntry } from '../store/eventFeedStore';
import './KillFeed.css';

const MAX_VISIBLE = 8;

/** Map event type to a display icon/symbol for visual distinction */
function entryIcon(entry: FeedEntry): string {
  switch (entry.type) {
    case 'unit_died':
      return '\u2620'; // skull
    case 'building_destroyed':
      return '\u2302'; // house/building
    default:
      return '\u2022'; // bullet
  }
}

export default function KillFeed() {
  const entries = useEventFeedStore((s) => s.entries);

  // Show most recent entries, newest at top
  const visible = entries.slice(-MAX_VISIBLE).reverse();

  if (visible.length === 0) return null;

  return (
    <div className="kill-feed">
      {visible.map((entry) => (
        <div key={entry.id} className="feed-entry">
          <span
            className={`feed-dot ${entry.team === 0 ? 'team-a' : 'team-b'}`}
          />
          <span className="feed-icon">{entryIcon(entry)}</span>
          <span className="feed-text">{entry.text}</span>
          <span className="feed-tick">t{entry.tick}</span>
        </div>
      ))}
    </div>
  );
}
