/**
 * A few counts side by side, each large with what it counts under it: two to a
 * row on a narrow screen, four on a wider one. A zero is set back, so that what
 * is not zero is read first. For light surfaces.
 */
export function Figures({ figures }: { figures: { label: string; value: number }[] }) {
  return (
    <dl className="grid grid-cols-2 gap-3 sm:grid-cols-4">
      {figures.map(({ label, value }) => (
        // The label is first for who listens, and under its number on screen
        <div key={label} className="flex flex-col-reverse">
          <dt className="text-sm text-muted">{label}</dt>
          <dd className={`font-display text-3xl tabular-nums ${value === 0 ? "text-muted" : ""}`}>
            {value}
          </dd>
        </div>
      ))}
    </dl>
  );
}
