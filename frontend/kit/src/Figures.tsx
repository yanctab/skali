import { formatNumber } from "./format";

const looks = {
  light: { row: "gap-3", box: "", label: "text-muted", zero: "text-muted" },
  // On the dark each count stands on a piece of glass of its own
  dark: {
    row: "gap-2.5",
    box: "rounded-figure border border-glass-line glass shadow-figure px-4 pt-3 pb-3.5",
    label: "text-on-hero/78",
    zero: "text-on-hero/78",
  },
};

interface FiguresProps {
  figures: { label: string; value: number }[];
  /** The surface it is on: `dark` for the hero. */
  on?: keyof typeof looks;
}

/**
 * A few counts side by side, each large with what it counts under it: three to
 * a row when there are three, else two on a narrow screen and four on a wider
 * one. A zero is set back, so that what is not zero is read first.
 */
export function Figures({ figures, on = "light" }: FiguresProps) {
  const columns = figures.length === 3 ? "grid-cols-3" : "grid-cols-2 sm:grid-cols-4";
  const look = looks[on];
  return (
    <dl className={`grid ${columns} ${look.row}`}>
      {figures.map(({ label, value }) => (
        // The label is first for who listens, and under its number on screen
        <div key={label} className={`flex min-w-0 flex-col-reverse justify-end ${look.box}`}>
          <dt className={`text-detail break-words ${look.label}`}>{label}</dt>
          <dd
            className={`font-display text-figure font-extrabold tabular-nums ${value === 0 ? look.zero : ""}`}
          >
            {formatNumber(value)}
          </dd>
        </div>
      ))}
    </dl>
  );
}
