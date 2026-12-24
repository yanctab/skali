import type { Client } from "@skali/client";
import {
  Button,
  FormField,
  Message,
  Panel,
  Row,
  RowList,
  SectionTitle,
  TextInput,
} from "@skali/kit";
import { useCallback, useEffect, useState, type ChangeEvent } from "react";
import { DeleteDocument } from "./DeleteDocument";
import { DocumentForm, fileTooLarge, refusal, type Draft } from "./DocumentForm";
import { dayMonth } from "./Reader";

/** A document as `GET /admin/documents` has it. */
interface Listed {
  id: number;
  title: string;
  section: string;
  file_name: string;
  changed: string;
}

/** What the form shows: a converted file that is not added yet, or a document. */
interface Shown {
  /** Null for a file that is not added yet. */
  id: number | null;
  fileName: string;
  draft: Draft;
}

const MOST_BYTES = 20 * 1024 * 1024;
const USUAL_SECTION = "Documents";

const sectionsOf = (documents: Listed[]) => [
  ...new Set(documents.map((document) => document.section)),
];

interface ListProps {
  documents: Listed[];
  /** The document shown last, whose button gets the focus back. */
  last: number | null;
  open: (id: number) => void;
}

/** The documents by section, in the order the server gives them. */
function List({ documents, last, open }: ListProps) {
  return sectionsOf(documents).map((section) => (
    <Panel key={section}>
      <SectionTitle>{section}</SectionTitle>
      <RowList>
        {documents
          .filter((document) => document.section === section)
          .map((document) => (
            <Row
              key={document.id}
              lead={
                <>
                  <span className="text-sm text-muted">Changed</span>
                  <span className="font-semibold">
                    {dayMonth.format(new Date(document.changed))}
                  </span>
                  <span className="text-sm text-muted">
                    {new Date(document.changed).getFullYear()}
                  </span>
                </>
              }
              title={document.title}
              marks={
                <Button
                  variant="secondary"
                  size="sm"
                  autoFocus={document.id === last}
                  aria-label={`Open ${document.title}`}
                  onClick={() => open(document.id)}
                >
                  Open
                </Button>
              }
            >
              <p>{document.file_name}</p>
            </Row>
          ))}
      </RowList>
    </Panel>
  ));
}

interface DocumentsTabProps {
  client: Client;
  moduleId: string;
}

/** The uploaded documents, and the ways to add, edit and delete one. */
export function DocumentsTab({ client, moduleId }: DocumentsTabProps) {
  const [documents, setDocuments] = useState<Listed[] | null>(null);
  const [shown, setShown] = useState<Shown | null>(null);
  const [reading, setReading] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  // What was just done to a document
  const [done, setDone] = useState<string | null>(null);
  // The form has been left: the focus comes back to the button of the
  // document it showed, or to the file field
  const [left, setLeft] = useState<{ id: number | null } | null>(null);

  const list = useCallback(async () => {
    try {
      const answer = await client.readModule<{ documents: Listed[] }>(moduleId, "/admin/documents");
      setDocuments(answer.documents);
    } catch {
      setMessage("The documents could not be loaded. Reload the page.");
    }
  }, [client, moduleId]);

  useEffect(() => {
    list();
  }, [list]);

  /** The section the preview starts with: none when the crawler has the usual one. */
  async function startingSection(): Promise<string> {
    const { source } = await client.readModule<{
      source: { sections: { name: string }[] } | null;
    }>(moduleId, "/admin/source");
    const taken = source?.sections.some((section) => section.name === USUAL_SECTION);
    return taken ? "" : USUAL_SECTION;
  }

  async function choose(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    // So that the same file can be chosen again
    event.target.value = "";
    if (!file) return;
    setMessage(null);
    setDone(null);
    if (file.size > MOST_BYTES) {
      setMessage(fileTooLarge);
      return;
    }
    setReading(true);
    try {
      const [converted, section] = await Promise.all([
        client.sendFile<{ title: string; markdown: string }>(
          moduleId,
          `/admin/documents/convert?name=${encodeURIComponent(file.name)}`,
          file,
        ),
        startingSection(),
      ]);
      setShown({ id: null, fileName: file.name, draft: { ...converted, section, url: "" } });
    } catch (error) {
      setMessage(refusal(error, "The file could not be read. Try again."));
    }
    setReading(false);
  }

  async function open(id: number) {
    setMessage(null);
    setDone(null);
    try {
      const { file_name, ...draft } = await client.readModule<Draft & { file_name: string }>(
        moduleId,
        `/admin/documents/${id}`,
      );
      setShown({ id, fileName: file_name, draft });
    } catch (error) {
      setMessage(refusal(error, "The document could not be opened. Try again."));
      list();
    }
  }

  /** Back to the list, read anew. */
  function leave(id: number | null) {
    setShown(null);
    setLeft({ id });
    list();
  }

  if (shown) {
    const { id, fileName } = shown;
    const path = `/admin/documents/${id}`;
    return (
      <div className="flex flex-col gap-4">
        <DocumentForm
          heading={id === null ? `Preview of ${fileName}` : `Edit ${fileName}`}
          previewOf={id === null ? fileName : undefined}
          draft={shown.draft}
          sections={sectionsOf(documents ?? [])}
          action={id === null ? "Add to library" : "Save changes"}
          failed={`The document could not be ${id === null ? "added" : "saved"}. Try again.`}
          cancel={() => leave(id)}
          save={async (draft) => {
            const document = { ...draft, file_name: fileName };
            if (id === null) {
              await client.postModule(moduleId, "/admin/documents", document);
            } else {
              await client.writeModule(moduleId, "PUT", path, document);
            }
            leave(id);
            setDone(`“${draft.title}” is ${id === null ? "added to the library" : "saved"}.`);
          }}
        />
        {id !== null && (
          <DeleteDocument
            title={shown.draft.title}
            remove={() => client.writeModule(moduleId, "DELETE", path)}
            onGone={() => {
              // Out of the list at once: its row would take the focus
              setDocuments((documents) => documents?.filter((other) => other.id !== id) ?? null);
              leave(null);
              setDone(`“${shown.draft.title}” is deleted.`);
            }}
          />
        )}
      </div>
    );
  }

  return (
    <div className="flex max-w-2xl flex-col gap-4">
      {/* There from the start, so that a screen reader hears it fill */}
      <p role="status" className="empty:hidden">
        {reading && "Reading the file…"}
        {done}
      </p>
      {message && <Message>{message}</Message>}
      <Panel>
        <FormField
          label="Add a document"
          hint="Word (.docx), ODT, PDF, Markdown (.md) or text (.txt), at most 20 MB. Pictures are left out, and you see the text before it is added."
        >
          <TextInput
            type="file"
            accept=".docx,.odt,.pdf,.md,.txt"
            autoFocus={left !== null && left.id === null}
            disabled={reading}
            onChange={choose}
          />
        </FormField>
      </Panel>
      {documents?.length === 0 && (
        <p className="text-muted">No documents yet. Choose a file to add the first.</p>
      )}
      {documents && <List documents={documents} last={left?.id ?? null} open={open} />}
    </div>
  );
}
