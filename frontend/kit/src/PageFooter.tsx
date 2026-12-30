import { madeBy } from "./texts";

interface PageFooterProps {
  /** The address of the logo that the bar at the top shows. */
  logo: string;
  /** Whose logo it is; null while it is not known. */
  name: string | null;
}

/**
 * The foot of every page: the logo, and who made the panel. Like the bar at the
 * top it is one surface with what it stands on: the page, or the panel of tiles,
 * which leaves room for it.
 */
export function PageFooter({ logo, name }: PageFooterProps) {
  return (
    <footer className="page-footer flex h-15 shrink-0 items-center justify-center gap-2.5 px-4">
      <img src={logo} alt={name ?? ""} className="size-9 object-contain" />
      <p lang="en" className="flex items-baseline gap-1.5 whitespace-nowrap">
        <span className="font-hand text-hand">{madeBy.words}</span>{" "}
        <strong className="relative top-0.75 font-wordmark text-wordmark font-bold">
          {madeBy.name}
        </strong>
      </p>
    </footer>
  );
}
