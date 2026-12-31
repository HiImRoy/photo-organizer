/**
 * Read-only star badge shown on top of a thumbnail.
 *
 * The interactive `RatingStars` control stays where it is (floating card
 * controls, detail panel, workflow panel). This badge exists so a rated asset
 * is recognisable at a glance in the grid and in the filmstrip, where the
 * interactive control is either hidden until hover or not rendered at all.
 */
export function RatingBadge({ rating, className }: { rating: number; className: string }) {
  const stars = Math.min(5, Math.max(0, Math.round(rating)));
  if (stars === 0) return null;
  return (
    <span className={className} role="img" aria-label={`${stars} 星`} title={`${stars} 星`}>
      {"★".repeat(stars)}
    </span>
  );
}
