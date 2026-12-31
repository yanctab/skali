import { Button, FormField, Message, Select, TextArea, TextInput } from "@skali/kit";
import { useEffect, useId, useRef, useState, type ComponentProps, type FormEvent } from "react";
import {
  calledByTeams,
  isGame,
  missing,
  movedTo,
  refusal,
  unsaved,
  values,
  type EventFields,
} from "./eventFields";
import type { Kind } from "./query";
import { kindName, kinds as everyKind } from "./schedule";
import { calendarTexts } from "./texts";

interface EventFormProps {
  initial: EventFields;
  /** The kinds there are to pick from; every kind without it. */
  kinds?: Kind[];
  /** The known team names, to pick one or type a new one. */
  teams: string[];
  /** The words on the button that saves. */
  submit: string;
  save: (event: ReturnType<typeof values>) => Promise<void>;
  cancel: () => void;
  /** Given for an event that is there: asks to delete it. */
  remove?: () => void;
  /** The delete is under way: its button takes no press. */
  removing?: boolean;
  /** Told whether closing the form would lose something typed in it. */
  onUnsaved?: (unsaved: boolean) => void;
}

/**
 * Escape in the form closes it, as Cancel does. The key is then used up, so
 * that a detail pane open beside the form stays.
 */
export function closeOnEscape(
  event: Pick<KeyboardEvent, "key" | "defaultPrevented" | "preventDefault">,
  cancel: () => void,
) {
  if (event.key !== "Escape" || event.defaultPrevented) return;
  event.preventDefault();
  cancel();
}

/** An event or a game, written by hand. */
export function EventForm({
  initial,
  kinds = [...everyKind],
  teams,
  submit,
  save,
  cancel,
  remove,
  removing,
  onUnsaved,
}: EventFormProps) {
  const [fields, setFields] = useState(initial);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  // Once a save was tried, what is missing is said, and goes as it is filled in
  const [tried, setTried] = useState(false);
  // The field a stopped save moves the focus to: a new object each time
  const [focusOn, setFocusOn] = useState<{ name: string } | null>(null);
  const form = useRef<HTMLFormElement>(null);
  const known = useId();
  const lacking = tried ? missing(fields) : {};

  // After the errors are drawn, so that the field is read out with its own. Out
  // and back, so that it is read out also when it had the focus already
  useEffect(() => {
    if (!focusOn) return;
    const field = form.current?.querySelector<HTMLElement>(`[name="${focusOn.name}"]`);
    field?.blur();
    field?.focus();
  }, [focusOn]);

  const changed = unsaved(fields, initial);
  useEffect(() => {
    onUnsaved?.(changed);
    // A form that is gone has nothing left to lose
    return () => onUnsaved?.(false);
  }, [changed, onUnsaved]);

  // Also the kind the event has, should the view not list it
  const offered = kinds.includes(initial.kind) ? kinds : [...kinds, initial.kind];

  function input(name: keyof EventFields) {
    return {
      name,
      value: fields[name],
      autoComplete: "off",
      onChange: (event: { target: { value: string } }) =>
        setFields({ ...fields, [name]: event.target.value }),
    };
  }

  const time = (props: ComponentProps<"input">) => (
    <TextInput type="datetime-local" required {...props} />
  );

  async function send(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setMessage(null);
    const lacks = Object.keys(missing(fields));
    if (lacks.length > 0) {
      setTried(true);
      setFocusOn({ name: lacks[0] });
      return;
    }
    setWaiting(true);
    try {
      await save(values(fields));
    } catch (error) {
      setMessage(refusal(error));
      setWaiting(false);
    }
  }

  return (
    <form
      ref={form}
      onSubmit={send}
      onKeyDown={(event) => closeOnEscape(event, cancel)}
      className="@container flex max-w-2xl flex-col gap-4"
    >
      {message && <Message>{message}</Message>}
      <FormField
        label={calendarTexts.titleLabel}
        hint={isGame(fields.kind) ? calendarTexts.titleHint : undefined}
        error={lacking.title}
      >
        {/* The form opens above what was tapped: the focus brings it into view. Not
            `required`: the form says what is missing in its own words */}
        <TextInput autoFocus aria-required={!calledByTeams(fields)} {...input("title")} />
      </FormField>
      <div className="grid gap-4 @md:grid-cols-2">
        <FormField label={calendarTexts.kind}>
          <Select {...input("kind")}>
            {offered.map((kind) => (
              <option key={kind} value={kind}>
                {kindName(kind)}
              </option>
            ))}
          </Select>
        </FormField>
        <FormField label={calendarTexts.team} hint={calendarTexts.teamHint}>
          <TextInput list={known} {...input("team")} />
        </FormField>
        <datalist id={known}>
          {teams.map((team) => (
            <option key={team} value={team} />
          ))}
        </datalist>
        <FormField label={calendarTexts.starts}>
          {time({
            value: fields.startsAt,
            onChange: (event) => setFields(movedTo(fields, event.target.value)),
          })}
        </FormField>
        <FormField label={calendarTexts.ends}>{time(input("endsAt"))}</FormField>
      </div>
      <FormField label={calendarTexts.venue}>
        <TextInput {...input("venue")} />
      </FormField>
      {isGame(fields.kind) && (
        <div className="grid gap-4 @md:grid-cols-2">
          <FormField label={calendarTexts.homeTeam} error={lacking.home}>
            <TextInput {...input("home")} />
          </FormField>
          <FormField label={calendarTexts.awayTeam} error={lacking.away}>
            <TextInput {...input("away")} />
          </FormField>
          <FormField label={calendarTexts.series}>
            <TextInput {...input("series")} />
          </FormField>
          <FormField label={calendarTexts.gathering} hint={calendarTexts.gatheringHint}>
            <TextInput type="time" {...input("gathering")} />
          </FormField>
        </div>
      )}
      <FormField label={calendarTexts.description}>
        <TextArea {...input("description")} />
      </FormField>
      <div className="flex items-center gap-2">
        <Button type="submit" aria-disabled={waiting}>
          {submit}
        </Button>
        <Button variant="quiet" onClick={cancel}>
          {calendarTexts.cancelForm}
        </Button>
        {/* Away from the two that are used most */}
        {remove && (
          <span className="ml-auto">
            <Button variant="quiet" aria-disabled={removing} onClick={remove}>
              {calendarTexts.delete}
            </Button>
          </span>
        )}
      </div>
    </form>
  );
}
