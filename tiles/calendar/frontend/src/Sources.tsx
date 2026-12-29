import { ApiError, type Client } from "@skali/client";
import {
  Badge,
  Button,
  CalendarDays,
  ConfirmDialog,
  Hint,
  Message,
  Panel,
  SectionTitle,
} from "@skali/kit";
import { useCallback, useEffect, useRef, useState } from "react";
import { SourceForm, type Source } from "./SourceForm";
import { calendarTexts } from "./texts";

/** A source as an admin is given it. */
export interface StoredSource extends Source {
  id: number;
  /** How many imported events are stored for it. */
  events: number;
}

interface TabProps {
  client: Client;
  moduleId: string;
}

/** The Sources tab: the list as the server has it, and the form of a new one. */
export function SourcesTab({ client, moduleId }: TabProps) {
  const [sources, setSources] = useState<StoredSource[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [adding, setAdding] = useState(false);

  const load = useCallback(
    () =>
      client.readModule<{ sources: StoredSource[] }>(moduleId, "/admin/sources").then(
        (answer) => {
          setSources(answer.sources);
          setFailed(false);
        },
        () => setFailed(true),
      ),
    [client, moduleId],
  );

  useEffect(() => void load(), [load]);

  /** Adds a source, or replaces the one with `id`, and reads the list back. */
  async function save(source: Source, id?: number) {
    const path = id === undefined ? "/admin/sources" : `/admin/sources/${id}`;
    await client.writeModule(moduleId, id === undefined ? "POST" : "PUT", path, source);
    await load();
  }

  return (
    <div className="flex max-w-2xl flex-col gap-4">
      {sources?.length === 0 && !adding && (
        <Panel>
          <p>{calendarTexts.noSources}</p>
        </Panel>
      )}
      {sources && (
        <SourceList
          sources={sources}
          save={save}
          remove={async (id) => {
            await client.writeModule(moduleId, "DELETE", `/admin/sources/${id}`);
            await load();
          }}
        />
      )}
      {adding ? (
        <Panel>
          <SectionTitle as="h2" icon={<CalendarDays size={20} />}>
            {calendarTexts.newSource}
          </SectionTitle>
          <SourceForm
            source={null}
            save={async (source) => {
              await save(source);
              setAdding(false);
            }}
            cancel={() => setAdding(false)}
          />
        </Panel>
      ) : (
        <div>
          <Button onClick={() => setAdding(true)}>{calendarTexts.addSource}</Button>
        </div>
      )}
      {failed && <Message>{calendarTexts.sourcesUnread}</Message>}
    </div>
  );
}

interface ListProps {
  sources: StoredSource[];
  save: (source: Source, id: number) => Promise<void>;
  remove: (id: number) => Promise<void>;
}

export function SourceList({ sources, save, remove }: ListProps) {
  return (
    <>
      {sources.map((source) => (
        <SourceCard
          key={source.id}
          source={source}
          save={(changed) => save(changed, source.id)}
          remove={() => remove(source.id)}
        />
      ))}
    </>
  );
}

/** Why a source was not deleted, by the server's reason. */
function notDeleted(error: unknown): string {
  if (error instanceof ApiError && error.reason === "sync_running") {
    return calendarTexts.deleteWhileSyncing;
  }
  return calendarTexts.sourceNotDeleted;
}

interface CardProps {
  source: StoredSource;
  save: (source: Source) => Promise<void>;
  remove: () => Promise<void>;
}

function SourceCard({ source, save, remove }: CardProps) {
  const [editing, setEditing] = useState(false);
  const [asking, setAsking] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const buttons = useRef<HTMLDivElement>(null);
  // The form and the question take the focus and do not give it back
  const refocus = useRef(false);

  useEffect(() => {
    if (editing || asking || !refocus.current) return;
    refocus.current = false;
    buttons.current?.querySelector("button")?.focus();
  }, [editing, asking]);

  function close() {
    refocus.current = true;
    setEditing(false);
  }

  async function confirm() {
    setAsking(false);
    setMessage(null);
    try {
      await remove();
    } catch (error) {
      setMessage(notDeleted(error));
    }
  }

  return (
    <Panel>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex min-w-0 flex-col gap-1">
          <SectionTitle as="h2" icon={<CalendarDays size={20} />}>
            {source.name}
          </SectionTitle>
          <div className="flex flex-wrap items-center gap-2">
            <Badge>{source.sync_daily ? calendarTexts.syncsDaily : calendarTexts.byHandOnly}</Badge>
            <Hint as="span">{calendarTexts.sourceEvents(source.events)}</Hint>
          </div>
        </div>
        {!editing && (
          <div ref={buttons} className="flex gap-2">
            <Button variant="secondary" size="sm" onClick={() => setEditing(true)}>
              {calendarTexts.edit}
              <span className="sr-only"> {source.name}</span>
            </Button>
            <Button
              variant="quiet"
              size="sm"
              onClick={() => {
                refocus.current = true;
                setAsking(true);
              }}
            >
              {calendarTexts.delete}
              <span className="sr-only"> {source.name}</span>
            </Button>
          </div>
        )}
      </div>
      {message && <Message>{message}</Message>}
      {editing && (
        <SourceForm
          source={source}
          save={async (changed) => {
            await save(changed);
            close();
          }}
          cancel={close}
        />
      )}
      {asking && (
        <ConfirmDialog
          destructive
          confirmLabel={calendarTexts.deleteSource}
          onConfirm={confirm}
          onCancel={() => setAsking(false)}
        >
          {calendarTexts.askDeleteSource(source.name, source.events)}
        </ConfirmDialog>
      )}
    </Panel>
  );
}
