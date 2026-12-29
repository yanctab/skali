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
import { contextTexts } from "./texts";

/** What a document is in the library, as the admin fills it in. */
export interface Draft {
  title: string;
  section: string;
  url: string;
  markdown: string;
}

/** Why the server refused a file or a document, by its reason: the name of the text. */
const refusals = {
  file_type_unknown: "fileTypeUnknown",
  file_too_large: "fileTooLarge",
  file_not_utf8: "fileNotUtf8",
  file_unreadable: "fileUnreadable",
  file_scanned: "fileScanned",
  text_too_large: "textTooLarge",
  converter_missing: "converterMissing",
  converter_busy: "converterBusy",
  conversion_too_slow: "conversionTooSlow",
  conversion_out_of_memory: "conversionOutOfMemory",
  title_missing: "titleMissing",
  section_missing: "sectionMissing",
  url_invalid: "urlInvalid",
  section_name_taken: "sectionNameTaken",
  no_document: "noDocument",
} as const;

export function refusal(error: unknown, otherwise: string): string {
  const reason = error instanceof ApiError ? error.reason : null;
  const text = refusals[(reason ?? "") as keyof typeof refusals];
  return text ? contextTexts[text] : otherwise;
}

/** The reason as the server would give it, for a file that is not even sent. */
export const fileTooLarge = () => contextTexts.fileTooLarge;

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
        {replaces !== undefined && <p>{contextTexts.replacesNotice(replaces)}</p>}
        {pdf && <p>{contextTexts.pdfNotice}</p>}
        <FormField label={contextTexts.title}>
          <TextInput required autoFocus {...input("title")} />
        </FormField>
        <FormField label={contextTexts.section} hint={contextTexts.sectionHint}>
          <TextInput required list={suggestions} {...input("section")} />
        </FormField>
        <datalist id={suggestions}>
          {sections.map((section) => (
            <option key={section} value={section} />
          ))}
        </datalist>
        <FormField label={contextTexts.sourceAddress} hint={contextTexts.sourceAddressHint}>
          <TextInput inputMode="url" autoComplete="off" spellCheck={false} {...input("url")} />
        </FormField>
        <FormField label={contextTexts.text} hint={contextTexts.textHint}>
          <TextArea rows={20} {...input("markdown")} />
        </FormField>
      </Panel>

      {/* Right over the button: the last thing read before saving */}
      <p className="font-semibold">{contextTexts.readByEveryone}</p>
      {message && <Message>{message}</Message>}
      <div className="flex flex-wrap items-center gap-3">
        <Button type="submit" aria-disabled={waiting}>
          {action}
        </Button>
        <Button variant="quiet" onClick={cancel}>
          {contextTexts.cancel}
        </Button>
      </div>
    </form>
  );
}
