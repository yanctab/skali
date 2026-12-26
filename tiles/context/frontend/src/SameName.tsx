import { Button, Files, Panel, Row, RowList, SectionTitle } from "@skali/kit";
import { ChangedOn, type Listed } from "./Listed";

interface SameNameProps {
  /** The name of the chosen file. */
  fileName: string;
  /** The documents whose file has that name. */
  documents: Listed[];
  replace: (document: Listed) => void;
  /** The file is added as a new document. */
  add: () => void;
  cancel: () => void;
}

/** What to do with a file whose name is that of a document's file. */
export function SameName({ fileName, documents, replace, add, cancel }: SameNameProps) {
  return (
    <div className="flex max-w-2xl flex-col gap-4">
      <Panel>
        <SectionTitle icon={<Files size={20} />}>
          The library already has a file named {fileName}
        </SectionTitle>
        <p>
          If this is a new edition, replace the old one, so that an LLM does not find both. You see
          the text before anything is changed.
        </p>
        <RowList>
          {documents.map((document, index) => (
            <Row
              key={document.id}
              lead={<ChangedOn changed={document.changed} />}
              title={document.title}
              marks={
                <Button
                  variant="secondary"
                  size="sm"
                  autoFocus={index === 0}
                  aria-label={`Replace ${document.title} in ${document.section}`}
                  onClick={() => replace(document)}
                >
                  Replace
                </Button>
              }
            >
              <p>In {document.section}</p>
            </Row>
          ))}
        </RowList>
      </Panel>
      <div className="flex flex-wrap items-center gap-3">
        <Button onClick={add}>Add as a new document</Button>
        <Button variant="quiet" onClick={cancel}>
          Cancel
        </Button>
      </div>
    </div>
  );
}
