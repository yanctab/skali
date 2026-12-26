import { ApiError, type Client } from "@skali/client";
import { Button, FileText, FileUp, Message, Panel, Row, RowList, SectionTitle } from "@skali/kit";
import { useCallback, useEffect, useRef, useState } from "react";
import { DeleteDocument } from "./DeleteDocument";
import { DocumentForm, fileTooLarge, refusal, type Draft } from "./DocumentForm";
import { FileField } from "./FileField";
import { ChangedOn, type Listed } from "./Listed";
import { SameName } from "./SameName";

/**
 * What the form shows: a converted file that is not added yet, a document, or
 * a converted file that is to replace a document's.
 */
interface Shown {
  /** Null for a file that is not added yet. */
  id: number | null;
  fileName: string;
  draft: Draft;
  /** The title of the document that the file is to replace. */
  replaces?: string;
}

/** A file as the server has converted it. */
interface Converted {
  title: string;
  markdown: string;
}

/** A file whose name is that of the file of one document or more. */
interface Question {
  fileName: string;
  converted: Converted;
  documents: Listed[];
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
      <SectionTitle icon={<FileText size={20} />}>{section}</SectionTitle>
      <RowList>
        {documents
          .filter((document) => document.section === section)
          .map((document) => (
            <Row
              key={document.id}
              lead={<ChangedOn changed={document.changed} />}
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

/** The uploaded documents, and the ways to add, edit, replace and delete one. */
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
  const [question, setQuestion] = useState<Question | null>(null);
  // Counts the moves of the admin, so that a file read too late is dropped
  const turns = useRef(0);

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

  /** Gives up on a file that is being read: the admin has gone elsewhere. */
  function move() {
    turns.current += 1;
    setReading(false);
    setMessage(null);
    setDone(null);
  }

  /** Makes ready what is shown next, and shows it unless the admin has gone elsewhere. */
  async function prepare<T>(work: () => Promise<T>, show: (made: T) => void) {
    move();
    const turn = turns.current;
    setReading(true);
    try {
      const made = await work();
      if (turn !== turns.current) return;
      show(made);
    } catch (error) {
      if (turn !== turns.current) return;
      setMessage(refusal(error, "The file could not be read. Try again."));
      // The document to be replaced is gone: so is the question about it
      if (error instanceof ApiError && error.reason === "no_document") {
        setQuestion(null);
        list();
      }
    }
    setReading(false);
  }

  async function convert(file: File): Promise<Converted> {
    return client.sendFile<Converted>(
      moduleId,
      `/admin/documents/convert?name=${encodeURIComponent(file.name)}`,
      file,
    );
  }

  async function newDocument(fileName: string, converted: Converted): Promise<Shown> {
    const section = await startingSection();
    return { id: null, fileName, draft: { ...converted, section, url: "" } };
  }

  /** The document with the new file's text; its title, section and address stay. */
  async function replacement(id: number, fileName: string, converted: Converted): Promise<Shown> {
    const { title, section, url } = await client.readModule<Draft>(
      moduleId,
      `/admin/documents/${id}`,
    );
    const draft = { title, section, url, markdown: converted.markdown };
    return { id, fileName, draft, replaces: title };
  }

  function tooLarge(file: File): boolean {
    if (file.size <= MOST_BYTES) return false;
    move();
    setMessage(fileTooLarge);
    return true;
  }

  /** A file chosen to be added: it may be a new edition of one that is there. */
  function add(file: File) {
    if (tooLarge(file)) return;
    prepare(
      async () => {
        const [converted, { documents }] = await Promise.all([
          convert(file),
          client.readModule<{ documents: Listed[] }>(moduleId, "/admin/documents"),
        ]);
        const same = documents.filter((document) => document.file_name === file.name);
        if (same.length > 0) {
          return { question: { fileName: file.name, converted, documents: same } };
        }
        return { preview: await newDocument(file.name, converted) };
      },
      (next) => {
        if (next.question) setQuestion(next.question);
        else setShown(next.preview);
      },
    );
  }

  /** A file chosen to replace that of the opened document. */
  function replace(id: number, file: File) {
    if (tooLarge(file)) return;
    prepare(async () => replacement(id, file.name, await convert(file)), setShown);
  }

  /** The question is answered, and the preview takes its place. */
  function answer(preview: () => Promise<Shown>) {
    prepare(preview, (shown) => {
      setQuestion(null);
      setShown(shown);
    });
  }

  async function open(id: number) {
    move();
    const turn = turns.current;
    try {
      const { file_name, ...draft } = await client.readModule<Draft & { file_name: string }>(
        moduleId,
        `/admin/documents/${id}`,
      );
      if (turn !== turns.current) return;
      setShown({ id, fileName: file_name, draft });
    } catch (error) {
      if (turn !== turns.current) return;
      setMessage(refusal(error, "The document could not be opened. Try again."));
      list();
    }
  }

  /** Back to the list, read anew. */
  function leave(id: number | null) {
    move();
    setShown(null);
    setQuestion(null);
    setLeft({ id });
    list();
  }

  // There from the start, so that a screen reader hears it fill
  const status = (
    <p role="status" className="empty:hidden">
      {reading && "Reading the file…"}
      {done}
    </p>
  );

  const notices = (
    <>
      {status}
      {message && <Message>{message}</Message>}
    </>
  );

  if (question) {
    const { fileName, converted, documents: same } = question;
    return (
      <div className="flex flex-col gap-4">
        <SameName
          fileName={fileName}
          documents={same}
          replace={({ id }) => answer(() => replacement(id, fileName, converted))}
          add={() => answer(() => newDocument(fileName, converted))}
          cancel={() => leave(null)}
        />
        {notices}
      </div>
    );
  }

  if (shown) {
    const { id, fileName, replaces } = shown;
    const path = `/admin/documents/${id}`;
    const kind = id === null ? "add" : replaces === undefined ? "edit" : "replace";
    const words = {
      add: { action: "Add to library", failed: "added", done: "added to the library" },
      edit: { action: "Save changes", failed: "saved", done: "saved" },
      replace: { action: "Replace document", failed: "replaced", done: "replaced" },
    }[kind];
    return (
      <div className="flex flex-col gap-4">
        {kind === "edit" && id !== null && (
          <div className="flex max-w-3xl flex-col gap-2">
            <Panel>
              <SectionTitle icon={<FileUp size={20} />}>New edition</SectionTitle>
              <FileField
                label="Replace with a new file"
                hint="For a new edition of the document. You see its text before anything is changed. What you have typed below and not saved is dropped."
                disabled={reading}
                choose={(file) => replace(id, file)}
              />
              {notices}
            </Panel>
          </div>
        )}
        <DocumentForm
          // The preview of a replacement starts from its own text
          key={kind}
          heading={kind === "edit" ? `Edit ${fileName}` : `Preview of ${fileName}`}
          previewOf={kind === "edit" ? undefined : fileName}
          replaces={replaces}
          draft={shown.draft}
          sections={sectionsOf(documents ?? [])}
          action={words.action}
          failed={`The document could not be ${words.failed}. Try again.`}
          cancel={() => leave(id)}
          save={async (draft) => {
            const document = { ...draft, file_name: fileName };
            if (id === null) {
              await client.postModule(moduleId, "/admin/documents", document);
            } else {
              const to = kind === "replace" ? `${path}?replace=true` : path;
              await client.writeModule(moduleId, "PUT", to, document);
            }
            leave(id);
            setDone(`“${draft.title}” is ${words.done}.`);
          }}
        />
        {kind === "edit" && (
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
      <Panel>
        <SectionTitle icon={<FileUp size={20} />}>New document</SectionTitle>
        <FileField
          label="Add a document"
          hint="Word (.docx), ODT, PDF, Markdown (.md) or text (.txt), at most 20 MB. Pictures are left out, and you see the text before it is added."
          autoFocus={left !== null && left.id === null}
          disabled={reading}
          choose={add}
        />
        {notices}
      </Panel>
      {documents?.length === 0 && (
        <p className="text-muted">No documents yet. Choose a file to add the first.</p>
      )}
      {documents && <List documents={documents} last={left?.id ?? null} open={open} />}
    </div>
  );
}
