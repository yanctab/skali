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

/** What leads a row: the day the text of a page, or of an uploaded document, last changed. */
export function ChangedOn({ changed, document }: { changed: string; document: boolean }) {
  return (
    <>
      <LeadNote>{document ? contextTexts.documentChanged : contextTexts.changed}</LeadNote>
      <span>{dayMonth.format(new Date(changed))}</span>
      <LeadNote>{new Date(changed).getFullYear()}</LeadNote>
    </>
  );
}
