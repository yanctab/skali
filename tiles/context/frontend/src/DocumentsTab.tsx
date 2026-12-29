import { ApiError, type Client } from "@skali/client";
import { Button, FileText, FileUp, Message, Panel, Row, RowList, SectionTitle } from "@skali/kit";
import { useCallback, useEffect, useRef, useState } from "react";
import { DeleteDocument } from "./DeleteDocument";
import { DocumentForm, fileTooLarge, refusal, type Draft } from "./DocumentForm";
import { FileField } from "./FileField";
import { ChangedOn, type Listed } from "./Listed";
import { bySection } from "./PagesTab";
import { SameName } from "./SameName";
import { contextTexts, usualSection } from "./texts";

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

const sectionsOf = (documents: Listed[]) => [
  ...new Set(documents.map((document) => document.section)),
];

/** The section the preview starts with: none when the crawler has the usual one. */
export async function startingSection(client: Client, moduleId: string): Promise<string> {
  const { source } = await client.readModule<{
    source: { sections: { name: string }[] } | null;
  }>(moduleId, "/admin/source");
  const taken = source?.sections.some((section) => section.name === usualSection);
  return taken ? "" : usualSection;
}

interface ListProps {
  documents: Listed[];
  /** The document shown last, whose button gets the focus back. */
  last: number | null;
  open: (id: number) => void;
}

/** The documents by section, the sections and their documents in the chosen language's order. */
export function DocumentList({ documents, last, open }: ListProps) {
  return bySection(documents).map(([section, inSection]) => (
    <Panel key={section}>
      <SectionTitle icon={<FileText size={20} />}>{section}</SectionTitle>
      <RowList>
        {inSection.map((document) => (
          <Row
            key={document.id}
            lead={<ChangedOn changed={document.changed} document />}
            title={document.title}
            marks={
              <Button
                variant="secondary"
                size="sm"
                autoFocus={document.id === last}
                aria-label={contextTexts.openPage(document.title)}
                onClick={() => open(document.id)}
              >
                {contextTexts.open}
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
      setMessage(contextTexts.documentsLoadFailed);
    }
  }, [client, moduleId]);

  useEffect(() => {
    list();
  }, [list]);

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
      setMessage(refusal(error, contextTexts.fileReadFailed));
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
    const section = await startingSection(client, moduleId);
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
    setMessage(fileTooLarge());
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
      setMessage(refusal(error, contextTexts.documentOpenFailed));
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
      {reading && contextTexts.readingFile}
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
      add: {
        action: contextTexts.addToLibrary,
        failed: contextTexts.addFailed,
        done: contextTexts.documentAdded,
      },
      edit: {
        action: contextTexts.saveChanges,
        failed: contextTexts.saveFailed,
        done: contextTexts.documentSaved,
      },
      replace: {
        action: contextTexts.replaceDocument,
        failed: contextTexts.replaceFailed,
        done: contextTexts.documentReplaced,
      },
    }[kind];
    return (
      <div className="flex flex-col gap-4">
        {kind === "edit" && id !== null && (
          <div className="flex max-w-3xl flex-col gap-2">
            <Panel>
              <SectionTitle icon={<FileUp size={20} />}>{contextTexts.newEdition}</SectionTitle>
              <FileField
                label={contextTexts.replaceFile}
                hint={contextTexts.replaceFileHint}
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
          heading={
            kind === "edit"
              ? contextTexts.editHeading(fileName)
              : contextTexts.previewHeading(fileName)
          }
          previewOf={kind === "edit" ? undefined : fileName}
          replaces={replaces}
          draft={shown.draft}
          sections={sectionsOf(documents ?? [])}
          action={words.action}
          failed={words.failed}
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
            setDone(words.done(draft.title));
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
              setDone(contextTexts.documentDeleted(shown.draft.title));
            }}
          />
        )}
      </div>
    );
  }

  return (
    <div className="flex max-w-2xl flex-col gap-4">
      <Panel>
        <SectionTitle icon={<FileUp size={20} />}>{contextTexts.newDocument}</SectionTitle>
        <FileField
          label={contextTexts.addDocument}
          hint={contextTexts.addDocumentHint}
          autoFocus={left !== null && left.id === null}
          disabled={reading}
          choose={add}
        />
        {notices}
      </Panel>
      {documents?.length === 0 && <p className="text-muted">{contextTexts.noDocuments}</p>}
      {documents && <DocumentList documents={documents} last={left?.id ?? null} open={open} />}
    </div>
  );
}
