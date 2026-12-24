import type { Client } from "@skali/client";
import { FormField, Message, Panel, Row, RowList, SectionTitle, TextInput } from "@skali/kit";
import { useCallback, useEffect, useState, type ChangeEvent } from "react";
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

/** A converted file that is not added yet. */
interface Preview {
  fileName: string;
  draft: Draft;
}

const MOST_BYTES = 20 * 1024 * 1024;
const USUAL_SECTION = "Documents";

const sectionsOf = (documents: Listed[]) => [
  ...new Set(documents.map((document) => document.section)),
];

/** The documents by section, in the order the server gives them. */
function List({ documents }: { documents: Listed[] }) {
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

/** The uploaded documents, and the way to add one. */
export function DocumentsTab({ client, moduleId }: DocumentsTabProps) {
  const [documents, setDocuments] = useState<Listed[] | null>(null);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [reading, setReading] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [added, setAdded] = useState<string | null>(null);
  // A preview has been left, so the focus comes back to the file field
  const [back, setBack] = useState(false);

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
    setAdded(null);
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
      setPreview({ fileName: file.name, draft: { ...converted, section, url: "" } });
    } catch (error) {
      setMessage(refusal(error, "The file could not be read. Try again."));
    }
    setReading(false);
  }

  function leave() {
    setPreview(null);
    setBack(true);
  }

  if (preview) {
    return (
      <DocumentForm
        heading={`Preview of ${preview.fileName}`}
        draft={preview.draft}
        sections={sectionsOf(documents ?? [])}
        cancel={leave}
        save={async (draft) => {
          await client.postModule(moduleId, "/admin/documents", {
            ...draft,
            file_name: preview.fileName,
          });
          leave();
          setAdded(draft.title);
          list();
        }}
      />
    );
  }

  return (
    <div className="flex max-w-2xl flex-col gap-4">
      {/* There from the start, so that a screen reader hears it fill */}
      <p role="status" className="empty:hidden">
        {reading && "Reading the file…"}
        {added && `“${added}” is added to the library.`}
      </p>
      {message && <Message>{message}</Message>}
      <Panel>
        <FormField
          label="Add a document"
          hint="A Markdown or text file (.md, .txt) of at most 20 MB. You see the text before it is added."
        >
          <TextInput
            type="file"
            accept=".md,.txt"
            autoFocus={back}
            disabled={reading}
            onChange={choose}
          />
        </FormField>
      </Panel>
      {documents?.length === 0 && (
        <p className="text-muted">No documents yet. Choose a file to add the first.</p>
      )}
      {documents && <List documents={documents} />}
    </div>
  );
}
