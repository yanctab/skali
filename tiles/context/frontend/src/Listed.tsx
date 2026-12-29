import { LeadNote } from "@skali/kit";
import { dayMonth } from "./Reader";
import { contextTexts } from "./texts";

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
      <LeadNote>{contextTexts.changed}</LeadNote>
      <span>{dayMonth.format(new Date(changed))}</span>
      <LeadNote>{new Date(changed).getFullYear()}</LeadNote>
    </>
  );
}
