import { Button, FormField, Message, Select, TextArea, TextInput } from "@skali/kit";
import { useId, useState, type ComponentProps, type FormEvent } from "react";
import { calledByTeams, isGame, movedTo, refusal, values, type EventFields } from "./eventFields";
import type { Kind } from "./query";
import { kindNames } from "./schedule";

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
}

/** An event or a game, written by hand. */
export function EventForm({
  initial,
  kinds = Object.keys(kindNames) as Kind[],
  teams,
  submit,
  save,
  cancel,
  remove,
}: EventFormProps) {
  const [fields, setFields] = useState(initial);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);
  const known = useId();
  // Also the kind the event has, should the view not list it
  const offered = kinds.includes(initial.kind) ? kinds : [...kinds, initial.kind];

  function input(name: keyof EventFields) {
    return {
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
    setWaiting(true);
    try {
      await save(values(fields));
    } catch (error) {
      setMessage(refusal(error));
      setWaiting(false);
    }
  }

  return (
    <form onSubmit={send} className="flex max-w-2xl flex-col gap-4">
      {message && <Message>{message}</Message>}
      <FormField
        label="Title"
        hint={isGame(fields.kind) ? "Can be left empty when both teams are filled in." : undefined}
      >
        {/* The form opens above what was tapped: the focus brings it into view */}
        <TextInput autoFocus required={!calledByTeams(fields)} {...input("title")} />
      </FormField>
      <div className="grid gap-4 sm:grid-cols-2">
        <FormField label="Kind">
          <Select {...input("kind")}>
            {offered.map((kind) => (
              <option key={kind} value={kind}>
                {kindNames[kind]}
              </option>
            ))}
          </Select>
        </FormField>
        <FormField label="Team" hint="Pick one or type a new one. Empty for a club event.">
          <TextInput list={known} {...input("team")} />
        </FormField>
        <datalist id={known}>
          {teams.map((team) => (
            <option key={team} value={team} />
          ))}
        </datalist>
        <FormField label="Starts">
          {time({
            value: fields.startsAt,
            onChange: (event) => setFields(movedTo(fields, event.target.value)),
          })}
        </FormField>
        <FormField label="Ends">{time(input("endsAt"))}</FormField>
      </div>
      <FormField label="Venue">
        <TextInput {...input("venue")} />
      </FormField>
      {isGame(fields.kind) && (
        <div className="grid gap-4 sm:grid-cols-2">
          <FormField label="Home team">
            <TextInput {...input("home")} />
          </FormField>
          <FormField label="Away team">
            <TextInput {...input("away")} />
          </FormField>
          <FormField label="Series">
            <TextInput {...input("series")} />
          </FormField>
          <FormField label="Gathering" hint="Empty when it is at the start.">
            <TextInput type="time" {...input("gathering")} />
          </FormField>
        </div>
      )}
      <FormField label="Description">
        <TextArea {...input("description")} />
      </FormField>
      <div className="flex items-center gap-2">
        <Button type="submit" disabled={waiting}>
          {submit}
        </Button>
        <Button variant="quiet" onClick={cancel}>
          Cancel
        </Button>
        {/* Away from the two that are used most */}
        {remove && (
          <span className="ml-auto">
            <Button variant="quiet" onClick={remove}>
              Delete
            </Button>
          </span>
        )}
      </div>
    </form>
  );
}
