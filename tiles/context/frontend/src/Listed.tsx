import { dayMonth } from "./Reader";

/** A document as `GET /admin/documents` has it. */
export interface Listed {
  id: number;
  title: string;
  section: string;
  file_name: string;
  changed: string;
}

/** What leads a document's row: the day its text last changed. */
export function ChangedOn({ changed }: { changed: string }) {
  return (
    <>
      <span className="text-sm text-muted">Changed</span>
      <span className="font-semibold">{dayMonth.format(new Date(changed))}</span>
      <span className="text-sm text-muted">{new Date(changed).getFullYear()}</span>
    </>
  );
}
