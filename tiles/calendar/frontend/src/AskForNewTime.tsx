import {
  Badge,
  Button,
  ClashMark,
  ConfirmDialog,
  FormField,
  Hint,
  Message,
  RequestMark,
  SectionTitle,
  TextArea,
  TextInput,
  focusWhenGone,
  type TilePageProps,
} from "@skali/kit";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { closeOnEscape } from "./EventForm";
import {
  blank,
  checkRows,
  removeDraft,
  rowProblem,
  saveDraft,
  type Draft,
  type Row,
  type Verdict,
} from "./requests";
import { clock, day, dayName, gameTitle, today, type CalendarEvent } from "./schedule";
import { calendarTexts } from "./texts";

/** The most suggestions one request has. */
const MOST = 3;

const empty: Row = { date: "", from: "", to: "" };

const rowsOf = (draft?: Draft): Row[] =>
  draft?.suggestions.map(({ date, from = "", to = "" }) => ({ date, from, to })) ?? [empty];

/** The server's answer to one suggestion: a word, and the games behind it. */
export function SuggestionVerdict({ verdict }: { verdict: Verdict }) {
  const { colour, games, too_short } = verdict;
  const [tone, word] = {
    green: ["secondary", calendarTexts.roomFree],
    orange: ["accent", calendarTexts.roomTight],
    red: ["danger", calendarTexts.roomNone],
  }[colour] as ["secondary" | "accent" | "danger", string];
  return (
    <div className="flex flex-col gap-1">
      <Badge tone={tone}>{word}</Badge>
      {too_short && <p>{calendarTexts.windowTooShort}</p>}
      {games.length > 0 && (
        <ul className="flex flex-col gap-1">
          {games.map((game, index) => (
            <li key={index} className="flex flex-wrap items-center gap-x-2">
              <ClashMark kind={game.mark} />
              <span>
                {game.team}: {gameTitle(game)}, {dayName(day(game.starts_at))}{" "}
                {game.all_day ? calendarTexts.allDay : clock(game.starts_at)}
              </span>
              {game.asked && <Hint as="span">{calendarTexts.askedFor}</Hint>}
              {game.drafted && <Hint as="span">{calendarTexts.inAnotherDraft}</Hint>}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

interface AskForNewTimeProps {
  client: TilePageProps["client"];
  moduleId: string;
  game: CalendarEvent;
  /** The reader's draft of this game, where there is one. */
  draft?: Draft;
  /** The calendar's, which says what day today is. */
  timezone?: string;
  /** A draft was saved or removed. */
  onDraft?: () => void;
}

/**
 * Ask for a new time, in a game's details: one to three suggestions, each
 * checked by the server as it is filled in. Saving keeps a draft and sends
 * nothing.
 */
export function AskForNewTime(props: AskForNewTimeProps) {
  const { draft, onDraft } = props;
  const [open, setOpen] = useState(false);
  // What was last done, said where the form was
  const [done, setDone] = useState<string | null>(null);
  const opener = useRef<HTMLButtonElement>(null);

  /** The form closes, and what it did is said and read again. */
  function close(said: string) {
    setOpen(false);
    setDone(said);
    onDraft?.();
  }

  if (open) {
    return (
      <AskForm
        {...props}
        opener={() => opener.current}
        onCancel={() => setOpen(false)}
        onSaved={() => close(calendarTexts.draftSaved)}
        onRemoved={() => close(calendarTexts.draftRemoved)}
      />
    );
  }
  return (
    <div className="flex flex-col items-start gap-2">
      {draft && <RequestMark state="draft" />}
      {done && <p role="status">{done}</p>}
      <Button
        ref={opener}
        variant="secondary"
        onClick={() => {
          setDone(null);
          setOpen(true);
        }}
      >
        {draft ? calendarTexts.changeDraft : calendarTexts.askNewTime}
      </Button>
    </div>
  );
}

/** Where the question before a draft is removed stands; `kept` once it was cancelled. */
export type RemoveStep = "closed" | "asked" | "kept";

/** What Remove draft and the two answers to its question do. */
export function removeSteps(to: (step: RemoveStep) => void, remove: () => void) {
  return {
    ask: () => to("asked"),
    cancel: () => to("kept"),
    confirm: () => {
      to("closed");
      remove();
    },
  };
}

/** After a cancel the focus goes back to the button that asked. */
export function focusKept(step: RemoveStep, button: Pick<HTMLElement, "focus"> | null) {
  if (step === "kept") button?.focus();
}

interface RemoveQuestionProps {
  game: CalendarEvent;
  onConfirm: () => void;
  onCancel: () => void;
}

/** Asks before a draft is removed, as before an event is deleted. */
export function RemoveQuestion({ game, onConfirm, onCancel }: RemoveQuestionProps) {
  return (
    <ConfirmDialog
      destructive
      confirmLabel={calendarTexts.removeDraft}
      onConfirm={onConfirm}
      onCancel={onCancel}
    >
      {calendarTexts.askRemoveDraft(gameTitle(game), dayName(day(game.starts_at)))}
    </ConfirmDialog>
  );
}

type AskFormProps = Omit<AskForNewTimeProps, "onDraft"> & {
  onCancel: () => void;
  onSaved: () => void;
  onRemoved: () => void;
  /** The button that opens the form, which has the focus once the form is gone. */
  opener?: () => HTMLElement | null;
};

/** The form that `AskForNewTime` opens. */
export function AskForm(props: AskFormProps) {
  const { client, moduleId, game, draft, timezone, onCancel, onSaved, onRemoved } = props;
  const { opener } = props;
  const [rows, setRows] = useState(() => rowsOf(draft));
  const [comment, setComment] = useState(draft?.comment ?? "");
  // Once a save was tried, what is missing is said
  const [tried, setTried] = useState(false);
  // What is being done with the draft, while it is
  const [waiting, setWaiting] = useState<"save" | "remove" | null>(null);
  const [unsaved, setUnsaved] = useState(false);
  const [unremoved, setUnremoved] = useState(false);
  // The verdicts, and the rows they are of
  const [checked, setChecked] = useState<{ rows: Row[]; verdicts: (Verdict | undefined)[] }>();
  const [unchecked, setUnchecked] = useState(false);
  const now = today(timezone);
  const [step, setStep] = useState<RemoveStep>("closed");
  const removeButton = useRef<HTMLButtonElement>(null);
  const removing = removeSteps(setStep, () => {
    if (draft) void remove(draft.id);
  });
  // Once the question is gone: until then the page under it takes no focus
  useEffect(() => focusKept(step, removeButton.current), [step]);

  useEffect(() => {
    let current = true;
    // Not at each key: a date is typed in parts
    const wait = setTimeout(() => {
      checkRows(client, moduleId, game.id, rows, now).then(
        (verdicts) => {
          if (!current) return;
          setChecked({ rows, verdicts });
          setUnchecked(false);
        },
        () => {
          if (current) setUnchecked(true);
        },
      );
    }, 300);
    return () => {
      current = false;
      clearTimeout(wait);
    };
  }, [client, moduleId, game.id, rows, now]);

  const change = (at: number, part: Partial<Row>) =>
    setRows(rows.map((row, index) => (index === at ? { ...row, ...part } : row)));

  const filled = rows.filter((row) => !blank(row));

  async function send(event: FormEvent) {
    event.preventDefault();
    setUnsaved(false);
    if (filled.length === 0 || filled.some((row) => rowProblem(row, now) !== null)) {
      setTried(true);
      return;
    }
    setWaiting("save");
    const sent = event.currentTarget;
    try {
      await saveDraft(client, moduleId, game.id, rows, comment);
      focusWhenGone(sent, () => [opener?.()]);
      onSaved();
    } catch {
      setUnsaved(true);
      setWaiting(null);
    }
  }

  async function remove(id: number) {
    setUnsaved(false);
    setUnremoved(false);
    setWaiting("remove");
    try {
      await removeDraft(client, moduleId, id);
      if (removeButton.current) focusWhenGone(removeButton.current, () => [opener?.()]);
      onRemoved();
    } catch {
      setUnremoved(true);
      setWaiting(null);
    }
  }

  /** What is said at a field: at once what is wrong, after a try what is missing. */
  function problem(row: Row, at: number) {
    const wrong = rowProblem(row, now);
    const missing = wrong === "date" && tried && (!blank(row) || (at === 0 && !filled.length));
    return {
      date: missing
        ? calendarTexts.dateMissing
        : wrong === "past"
          ? calendarTexts.datePast
          : undefined,
      from: wrong === "from" ? calendarTexts.fromMissing : undefined,
      to: wrong === "to" ? calendarTexts.toEarly : undefined,
    };
  }

  const form = (
    <form
      noValidate
      onSubmit={send}
      onKeyDown={(event) => closeOnEscape(event, onCancel)}
      className="flex flex-col gap-4"
    >
      <div className="flex flex-col gap-1">
        <SectionTitle as="h3">{calendarTexts.askNewTime}</SectionTitle>
        <Hint>{calendarTexts.askHint}</Hint>
        <Hint>{calendarTexts.windowHint}</Hint>
      </div>
      {unsaved && <Message>{calendarTexts.draftUnsaved}</Message>}
      {unchecked && <Message>{calendarTexts.checkFailed}</Message>}
      {rows.map((row, at) => {
        const error = problem(row, at);
        const verdict = checked?.rows === rows ? checked.verdicts[at] : undefined;
        return (
          <fieldset key={at} className="flex flex-col gap-2">
            <legend className="mb-1.5">{calendarTexts.suggestion(at + 1)}</legend>
            <FormField label={calendarTexts.suggestedDate} error={error.date}>
              <TextInput
                // The form is below what was pressed: the focus brings it into view
                autoFocus={at === 0}
                type="date"
                min={now}
                value={row.date}
                onChange={(e) => change(at, { date: e.target.value })}
              />
            </FormField>
            <div className="grid grid-cols-2 gap-3">
              <FormField label={calendarTexts.windowFrom} error={error.from}>
                <TextInput
                  type="time"
                  value={row.from}
                  onChange={(e) => change(at, { from: e.target.value })}
                />
              </FormField>
              <FormField label={calendarTexts.windowTo} error={error.to}>
                <TextInput
                  type="time"
                  value={row.to}
                  onChange={(e) => change(at, { to: e.target.value })}
                />
              </FormField>
            </div>
            <div role="status">{verdict && <SuggestionVerdict verdict={verdict} />}</div>
            {rows.length > 1 && (
              <div>
                <Button
                  variant="quiet"
                  size="sm"
                  onClick={() => setRows(rows.filter((_, index) => index !== at))}
                >
                  {calendarTexts.removeSuggestion}
                  <span className="sr-only"> {calendarTexts.suggestion(at + 1)}</span>
                </Button>
              </div>
            )}
          </fieldset>
        );
      })}
      {rows.length < MOST && (
        <div>
          <Button variant="secondary" size="sm" onClick={() => setRows([...rows, empty])}>
            {calendarTexts.addSuggestion}
          </Button>
        </div>
      )}
      <FormField label={calendarTexts.requestComment}>
        <TextArea maxLength={1000} value={comment} onChange={(e) => setComment(e.target.value)} />
      </FormField>
      {/* By the button that was pressed, which is at the foot of a long form */}
      {unremoved && <Message>{calendarTexts.draftNotRemoved}</Message>}
      <div className="flex flex-wrap items-center gap-2">
        <Button type="submit" aria-disabled={waiting !== null} aria-busy={waiting === "save"}>
          {calendarTexts.saveDraft}
        </Button>
        <Button variant="quiet" onClick={onCancel}>
          {calendarTexts.cancelForm}
        </Button>
        {/* Away from the two that are used most */}
        {draft && (
          <span className="ml-auto">
            <Button
              ref={removeButton}
              variant="quiet"
              aria-disabled={waiting !== null}
              aria-busy={waiting === "remove"}
              onClick={removing.ask}
            >
              {calendarTexts.removeDraft}
            </Button>
          </span>
        )}
      </div>
    </form>
  );
  return (
    <>
      {form}
      {/* Outside the form, where Escape would close the form as well */}
      {step === "asked" && (
        <RemoveQuestion game={game} onConfirm={removing.confirm} onCancel={removing.cancel} />
      )}
    </>
  );
}
