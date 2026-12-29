import { Button, Files, Panel, Row, RowList, SectionTitle } from "@skali/kit";
import { ChangedOn, type Listed } from "./Listed";
import { contextTexts } from "./texts";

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
        <SectionTitle icon={<Files size={20} />}>{contextTexts.sameName(fileName)}</SectionTitle>
        <p>{contextTexts.sameNameHint}</p>
        <RowList>
          {documents.map((document, index) => (
            <Row
              key={document.id}
              lead={<ChangedOn changed={document.changed} document />}
              title={document.title}
              marks={
                <Button
                  variant="secondary"
                  size="sm"
                  autoFocus={index === 0}
                  aria-label={contextTexts.replaceNamed(document.title, document.section)}
                  onClick={() => replace(document)}
                >
                  {contextTexts.replace}
                </Button>
              }
            >
              <p>{contextTexts.inSection(document.section)}</p>
            </Row>
          ))}
        </RowList>
      </Panel>
      <div className="flex flex-wrap items-center gap-3">
        <Button onClick={add}>{contextTexts.addAsNew}</Button>
        <Button variant="quiet" onClick={cancel}>
          {contextTexts.cancel}
        </Button>
      </div>
    </div>
  );
}
