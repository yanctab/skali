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
  focusWhenGone,
  rowsBeside,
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
  // A new source's form goes when it is saved: its button takes the focus back
  const added = useRef(false);
  const adder = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (adding || !added.current) return;
    added.current = false;
    adder.current?.querySelector("button")?.focus();
  }, [adding]);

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
      {/* Where the focus goes when the last source is deleted */}
      <div data-new-source>
        {adding ? (
          <Panel>
            <SectionTitle as="h2" icon={<CalendarDays size={20} />}>
              {calendarTexts.newSource}
            </SectionTitle>
            <SourceForm
              source={null}
              save={async (source) => {
                await save(source);
                added.current = true;
                setAdding(false);
              }}
              cancel={() => setAdding(false)}
            />
          </Panel>
        ) : (
          <div ref={adder}>
            <Button onClick={() => setAdding(true)}>{calendarTexts.addSource}</Button>
          </div>
        )}
      </div>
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
  if (sources.length === 0) return null;
  return (
    <ul className="flex flex-col gap-4">
      {sources.map((source) => (
        <li key={source.id} tabIndex={-1}>
          <SourceCard
            source={source}
            save={(changed) => save(changed, source.id)}
            remove={() => remove(source.id)}
          />
        </li>
      ))}
    </ul>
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
  // The Delete button while the question is open
  const [asking, setAsking] = useState<HTMLElement | null>(null);
  const [removing, setRemoving] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const buttons = useRef<HTMLDivElement>(null);
  // The form takes the focus and does not give it back
  const refocus = useRef(false);

  useEffect(() => {
    if (editing || !refocus.current) return;
    refocus.current = false;
    buttons.current?.querySelector("button")?.focus();
  }, [editing]);

  function close() {
    refocus.current = true;
    setEditing(false);
  }

  async function confirm(from: HTMLElement) {
    // The card goes: to the next source, the one before, or the new one's place
    const beside = rowsBeside(from);
    focusWhenGone(from, () => [
      ...beside,
      document.querySelector("[data-new-source] :is(input, button)"),
    ]);
    setAsking(null);
    setMessage(null);
    setRemoving(true);
    try {
      await remove();
    } catch (error) {
      setMessage(notDeleted(error));
      setRemoving(false);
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
              aria-disabled={removing}
              onClick={(event) => setAsking(event.currentTarget)}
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
          onConfirm={() => void confirm(asking)}
          onCancel={() => setAsking(null)}
        >
          {calendarTexts.askDeleteSource(source.name, source.events)}
        </ConfirmDialog>
      )}
    </Panel>
  );
}
