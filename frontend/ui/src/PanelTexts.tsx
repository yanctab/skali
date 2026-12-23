// The panel's name and welcome section in the edit view. Unlike the tiles and
// sections, the fields are saved together, with one button.

import { ApiError, type Panel, type PanelTextsChange } from "@skali/client";
import { Button, FormField, Message, TextInput } from "@skali/kit";
import { useId, useState, type FormEvent } from "react";
import { client } from "./client";
import { theme } from "./theme";

type TextName = "name" | "label" | "heading" | "description";

type Texts = Record<TextName, string>;

/** The most characters of each text; the server has the same limits. */
const limits: Record<TextName, number> = { name: 40, label: 40, heading: 80, description: 300 };

/** Why the server refused the texts, by its reason. */
const refusals: Record<string, string> = {
  name_too_long: "The name is too long.",
  label_too_long: "The label is too long.",
  heading_too_long: "The heading is too long.",
  description_too_long: "The short description is too long.",
};

function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  return refusals[reason ?? ""] ?? "Could not save the texts. Try again.";
}

/** The text as the server stores it: line breaks are spaces, and none around it. */
function clean(text: string): string {
  return text.replace(/\r\n|[\n\r\v\f\u0085\u2028\u2029]/g, " ").trim();
}

/** The length as the server counts it: in characters, not UTF-16 units. */
function length(text: string): number {
  return [...clean(text)].length;
}

function mapTexts(make: (name: TextName) => string): Texts {
  return {
    name: make("name"),
    label: make("label"),
    heading: make("heading"),
    description: make("description"),
  };
}

const field =
  "w-full rounded-[10px] border border-on-hero/35 bg-black/22 px-3.5 py-2.5 font-normal text-on-hero placeholder:text-on-hero/66";

interface TextFieldProps {
  name: TextName;
  label: string;
  hint: string;
  placeholder?: string;
  value: string;
  onChange: (value: string) => void;
}

function TextField({ name, label, hint, placeholder, value, onChange }: TextFieldProps) {
  const id = useId();
  const count = length(value);
  const limit = limits[name];
  const tooLong = count > limit;
  const props = {
    value,
    placeholder,
    "aria-invalid": tooLong,
    "aria-describedby": `${id}-hint ${id}-count`,
  };
  return (
    <div>
      <FormField label={label}>
        {name === "description" ? (
          <textarea
            {...props}
            rows={3}
            onChange={(event) => onChange(event.target.value)}
            className={`${field} text-[1.0625rem]`}
          />
        ) : (
          <TextInput
            {...props}
            onChange={(event) => onChange(event.target.value)}
            className={
              name === "heading"
                ? `${field} font-display text-[clamp(1.5rem,4vw,2.25rem)] leading-[1.15] font-extrabold tracking-[-0.02em]`
                : `${field} text-[1.0625rem]`
            }
          />
        )}
      </FormField>
      <div className="mt-1.5 flex justify-between gap-3 text-sm text-on-hero/77">
        <span id={`${id}-hint`}>{hint}</span>
        <span
          id={`${id}-count`}
          className={`shrink-0 tabular-nums ${tooLong ? "font-bold text-accent" : ""}`}
        >
          {count} of {limit}
          {tooLong && ", too long"}
        </span>
      </div>
    </div>
  );
}

interface PanelTextsProps {
  panel: Panel;
  onSaved: () => void;
}

export function PanelTexts({ panel, onSaved }: PanelTextsProps) {
  // What is stored, as far as this form knows. Both are kept from when the edit
  // view was opened: a new fetch of the panel does not touch what was typed
  const [stored, setStored] = useState(() => ({
    texts: mapTexts((name) => panel[name] ?? ""),
    shown: panel.show_welcome,
  }));
  const [texts, setTexts] = useState(stored.texts);
  const [shown, setShown] = useState(stored.shown);
  const [message, setMessage] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const switchHint = useId();

  const names = Object.keys(limits) as TextName[];
  const tooLong = names.some((name) => length(texts[name]) > limits[name]);

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const cleaned = mapTexts((name) => clean(texts[name]));
    const change: PanelTextsChange = {};
    for (const name of names) {
      if (cleaned[name] !== stored.texts[name]) {
        change[name] = cleaned[name];
      }
    }
    if (shown !== stored.shown) {
      change.show_welcome = shown;
    }
    setMessage(null);
    setSaved(false);
    setWaiting(true);
    try {
      if (Object.keys(change).length > 0) {
        await client.updatePanelTexts(change);
        onSaved();
      }
      setStored({ texts: cleaned, shown });
      // As stored, except what was typed on while it was being saved
      setTexts((now) =>
        mapTexts((name) => (now[name] === texts[name] ? cleaned[name] : now[name])),
      );
      setSaved(true);
    } catch (error) {
      setMessage(refusal(error));
    } finally {
      setWaiting(false);
    }
  }

  const bind = (name: TextName) => ({
    name,
    value: texts[name],
    onChange: (value: string) => {
      setTexts((now) => ({ ...now, [name]: value }));
      setSaved(false);
    },
  });

  return (
    <form
      onSubmit={save}
      aria-label="Name and welcome section"
      className="mb-11 flex max-w-184 flex-col gap-4 rounded-2xl border border-dashed border-on-hero/40 p-5"
    >
      <TextField
        {...bind("name")}
        label="Name"
        hint="Shown in the menu bar and the browser tab. Empty shows the built-in name"
        placeholder={theme.name}
      />
      <div className="border-t border-on-hero/25 pt-3">
        <label className="flex min-h-11 cursor-pointer items-center gap-3 text-[1.0625rem] font-semibold">
          <input
            type="checkbox"
            checked={shown}
            aria-describedby={switchHint}
            onChange={(event) => {
              setShown(event.target.checked);
              setSaved(false);
            }}
            className="size-5.5 shrink-0 cursor-pointer accent-accent"
          />
          Show the welcome section
        </label>
        <p id={switchHint} className="text-[0.9375rem] text-on-hero/84">
          {shown
            ? "Leave all three texts empty to start with the tiles."
            : "Hidden. The texts are kept, and only admins can see them here."}
        </p>
      </div>
      <TextField
        {...bind("label")}
        label="Label"
        hint="Small text above the heading. Empty leaves it out"
      />
      <TextField {...bind("heading")} label="Heading" hint="Empty leaves it out" />
      <TextField
        {...bind("description")}
        label="Short description"
        hint="Visitors see this without logging in. Empty leaves it out"
      />
      {message && <Message>{message}</Message>}
      <div className="flex items-center gap-4">
        <Button variant="accent" type="submit" disabled={waiting || tooLong}>
          Save
        </Button>
        {/* Always there, so that screen readers notice when it gets its text */}
        <p role="status">{saved && "Saved."}</p>
      </div>
    </form>
  );
}
