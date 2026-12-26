import { ApiError } from "@skali/client";
import {
  Button,
  FilePen,
  FormField,
  Message,
  Panel,
  SectionTitle,
  TextArea,
  TextInput,
} from "@skali/kit";
import { useId, useState, type FormEvent } from "react";

/** What a document is in the library, as the admin fills it in. */
export interface Draft {
  title: string;
  section: string;
  url: string;
  markdown: string;
}

/** Why the server refused a file or a document, by its reason. */
const refusals: Record<string, string> = {
  file_type_unknown:
    "Only .docx, .odt, .pdf, .md and .txt files can be used. Save an older .doc file as .docx.",
  file_too_large: "The file is larger than 20 MB. Choose a smaller one, or split it.",
  file_not_utf8: "The file is not UTF-8 text. Save it as UTF-8 and choose it again.",
  file_unreadable:
    "The file could not be read. Check that it opens without a password, and that its name ends as its type does.",
  file_scanned:
    "The PDF has no text, only pictures, as scanned pages do. Choose a file with text, such as the one the pages were printed from.",
  text_too_large: "The text is larger than 1 MB. Split it into several documents.",
  converter_missing:
    "This server has no converter for this type of file. Use a .md or .txt file, or ask whoever runs skali to install pandoc (Word and ODT) or poppler (PDF).",
  converter_busy: "Another file is being read. Choose the file again in a moment.",
  conversion_too_slow: "The file took too long to read. Split it into several documents.",
  conversion_out_of_memory:
    "The file needs more memory than the server gives. Remove large pictures, or split it.",
  title_missing: "Give the document a title.",
  section_missing: "Give the document a section.",
  url_invalid: "The source address has to begin with http:// or https://, or be left empty.",
  section_name_taken:
    "The Svenskalag source has a section of that name. Give the document another section.",
  no_document: "The document is no longer in the library.",
};

export function refusal(error: unknown, otherwise: string): string {
  const reason = error instanceof ApiError ? error.reason : null;
  return refusals[reason ?? ""] ?? otherwise;
}

/** The reason as the server would give it, for a file that is not even sent. */
export const fileTooLarge = refusals.file_too_large;

interface DocumentFormProps {
  heading: string;
  /** The name of the file, when its text is not added yet. */
  previewOf?: string;
  /** The title of the document whose text the file's takes the place of. */
  replaces?: string;
  draft: Draft;
  /** The sections offered to choose from; another may be typed. */
  sections: string[];
  /** The word on the button that saves. */
  action: string;
  /** What to say when saving fails for no reason the server gives. */
  failed: string;
  save: (draft: Draft) => Promise<void>;
  cancel: () => void;
}

/** A document's title, section, address and text, to see and correct. */
export function DocumentForm({
  heading,
  previewOf,
  replaces,
  draft,
  sections,
  action,
  failed,
  save,
  cancel,
}: DocumentFormProps) {
  const [shown, setShown] = useState(draft);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const suggestions = useId();
  const pdf = previewOf?.toLowerCase().endsWith(".pdf");

  function input(name: keyof Draft) {
    return {
      value: shown[name],
      onChange: (event: { target: { value: string } }) =>
        setShown({ ...shown, [name]: event.target.value }),
    };
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (waiting) return;
    setMessage(null);
    setWaiting(true);
    try {
      await save(shown);
    } catch (error) {
      setMessage(refusal(error, failed));
      setWaiting(false);
    }
  }

  return (
    <form onSubmit={submit} className="flex max-w-3xl flex-col gap-4">
      <Panel>
        <SectionTitle icon={<FilePen size={20} />}>{heading}</SectionTitle>
        {replaces !== undefined && (
          <p>
            Saving puts this text in place of the text of “{replaces}”. Changes made by hand to the
            old text are lost.
          </p>
        )}
        {pdf && (
          <p>
            A PDF gives plain text: headings and tables are mostly lost. Check the title, which may
            be only the file’s name, and the text for words that lost their hyphen at a line end and
            for page headers or footers that remain.
          </p>
        )}
        <FormField label="Title">
          <TextInput required autoFocus {...input("title")} />
        </FormField>
        <FormField label="Section" hint="Choose one that is used already, or type a new one.">
          <TextInput required list={suggestions} {...input("section")} />
        </FormField>
        <datalist id={suggestions}>
          {sections.map((section) => (
            <option key={section} value={section} />
          ))}
        </datalist>
        <FormField
          label="Source address"
          hint="Where the document is also published, if it is. It begins with http:// or https://."
        >
          <TextInput inputMode="url" autoComplete="off" spellCheck={false} {...input("url")} />
        </FormField>
        <FormField label="Text" hint="In Markdown, as an LLM gets it. Correct what came out wrong.">
          <TextArea rows={20} {...input("markdown")} />
        </FormField>
      </Panel>

      {/* Right over the button: the last thing read before saving */}
      <p className="font-semibold">
        Everyone who may read the library can read this document, and so can their LLM.
      </p>
      {message && <Message>{message}</Message>}
      <div className="flex flex-wrap items-center gap-3">
        <Button type="submit" aria-disabled={waiting}>
          {action}
        </Button>
        <Button variant="quiet" onClick={cancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
