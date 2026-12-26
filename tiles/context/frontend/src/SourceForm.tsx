import { ApiError } from "@skali/client";
import {
  Ban,
  Button,
  FormField,
  Globe,
  LayoutList,
  Message,
  Panel,
  SectionTitle,
  Select,
  Summary,
  TextArea,
  TextInput,
  Timer,
} from "@skali/kit";
import { useState, type FormEvent } from "react";

interface Section {
  name: string;
  description: string;
  patterns: string[];
  interval: string;
}

/** The website the library is filled from. */
export interface Source {
  start_url: string;
  other_urls: string[];
  sections: Section[];
  excludes: string[];
  pause_ms: number;
  max_pages: number;
  user_agent: string;
  content_ids: string[];
  cut_at: string[];
  remove: string[];
}

/** Why the server refused a source, by its reason. */
const refusals: Record<string, string> = {
  start_url_invalid: "The start address has to begin with http:// or https://.",
  other_url_invalid: "Every other address has to begin with http:// or https://.",
  pattern_invalid: "Every path, in a section or an exclude, has to start with /.",
  interval_unknown: "A section has an interval that is not known. Choose one from its list.",
  section_name_empty: "Every section needs a name.",
  section_name_twice: "Two sections have the same name. Give each its own.",
  section_name_of_documents:
    "Documents already use one of these section names. Rename the section here, or give the documents another section on the Documents tab.",
};

function refusal(error: unknown): string {
  const reason = error instanceof ApiError ? error.reason : null;
  return refusals[reason ?? ""] ?? "Could not save the source. Check the values and try again.";
}

const intervals = [
  { value: "1d", label: "Every day" },
  { value: "7d", label: "Every week" },
  { value: "30d", label: "Every 30 days" },
  { value: "once", label: "Once" },
];

const lines = (values: string[]) => values.join("\n");

let lastKey = 0;

/** The source as the fields show it: lists one value a line, the pause in seconds. */
function fields(source: Source) {
  return {
    startUrl: source.start_url,
    otherUrls: lines(source.other_urls),
    sections: source.sections.map((section) => ({
      ...section,
      patterns: lines(section.patterns),
      key: ++lastKey,
    })),
    excludes: lines(source.excludes),
    pause: String(source.pause_ms / 1000),
    maxPages: String(source.max_pages),
    userAgent: source.user_agent,
    contentIds: lines(source.content_ids),
    cutAt: lines(source.cut_at),
    remove: lines(source.remove),
  };
}

type Fields = ReturnType<typeof fields>;
type SectionFields = Fields["sections"][number];
type Text = Exclude<keyof Fields, "sections">;

function values(shown: Fields): Source {
  return {
    start_url: shown.startUrl,
    other_urls: shown.otherUrls.split("\n"),
    sections: shown.sections.map(({ name, description, patterns, interval }) => ({
      name,
      description,
      interval,
      patterns: patterns.split("\n"),
    })),
    excludes: shown.excludes.split("\n"),
    pause_ms: Math.round(Number(shown.pause) * 1000),
    max_pages: Number(shown.maxPages),
    user_agent: shown.userAgent,
    content_ids: shown.contentIds.split("\n"),
    cut_at: shown.cutAt.split("\n"),
    remove: shown.remove.split("\n"),
  };
}

const plain = { spellCheck: false, autoComplete: "off", autoCapitalize: "none" };

interface SourceFormProps {
  source: Source;
  /** Stores the source and gives it as stored. */
  save: (source: Source) => Promise<Source>;
}

export function SourceForm({ source, save }: SourceFormProps) {
  const [shown, setShown] = useState(() => fields(source));
  const [saved, setSaved] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  function change(next: Partial<Fields>) {
    setShown({ ...shown, ...next });
    setSaved(false);
  }

  function changeSection(key: number, next: Partial<SectionFields>) {
    change({
      sections: shown.sections.map((section) =>
        section.key === key ? { ...section, ...next } : section,
      ),
    });
  }

  function input(name: Text) {
    return {
      value: shown[name],
      onChange: (event: { target: { value: string } }) => change({ [name]: event.target.value }),
    };
  }

  function addSection() {
    const section = { name: "", description: "", patterns: "", interval: "7d", key: ++lastKey };
    change({ sections: [...shown.sections, section] });
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSaved(false);
    setMessage(null);
    setWaiting(true);
    try {
      setShown(fields(await save(values(shown))));
      setSaved(true);
    } catch (error) {
      setMessage(refusal(error));
    }
    setWaiting(false);
  }

  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <Panel>
        <SectionTitle icon={<Globe size={20} />}>Website</SectionTitle>
        <FormField label="Start address">
          <TextInput required inputMode="url" {...plain} {...input("startUrl")} />
        </FormField>
        <FormField label="Other addresses" hint="Of the same site, one a line.">
          <TextArea rows={2} {...plain} {...input("otherUrls")} />
        </FormField>
      </Panel>

      <Panel>
        <SectionTitle icon={<LayoutList size={20} />}>Sections</SectionTitle>
        <p className="text-muted">
          Only pages that match a section are fetched. Add the paths of your own teams. A * stands
          for any text.
        </p>
        <ul aria-label="Sections" className="flex flex-col divide-y divide-border">
          {shown.sections.map((section, index) => (
            <li key={section.key} className="py-4">
              <fieldset className="flex flex-col gap-3">
                <legend className="sr-only">{section.name || `Section ${index + 1}`}</legend>
                <div className="grid gap-3 sm:grid-cols-[1fr_12rem]">
                  <FormField label="Name">
                    <TextInput
                      required
                      value={section.name}
                      onChange={(event) => changeSection(section.key, { name: event.target.value })}
                    />
                  </FormField>
                  <FormField label="Fetched">
                    <Select
                      value={section.interval}
                      onChange={(event) =>
                        changeSection(section.key, { interval: event.target.value })
                      }
                    >
                      {intervals.map(({ value, label }) => (
                        <option key={value} value={value}>
                          {label}
                        </option>
                      ))}
                    </Select>
                  </FormField>
                </div>
                <FormField label="Description">
                  <TextInput
                    value={section.description}
                    onChange={(event) =>
                      changeSection(section.key, { description: event.target.value })
                    }
                  />
                </FormField>
                <FormField label="Paths" hint="One a line, each starting with /.">
                  <TextArea
                    rows={3}
                    {...plain}
                    value={section.patterns}
                    onChange={(event) =>
                      changeSection(section.key, { patterns: event.target.value })
                    }
                  />
                </FormField>
                <div>
                  <Button
                    variant="quiet"
                    size="sm"
                    onClick={() =>
                      change({ sections: shown.sections.filter(({ key }) => key !== section.key) })
                    }
                  >
                    Remove section<span className="sr-only"> {section.name}</span>
                  </Button>
                </div>
              </fieldset>
            </li>
          ))}
        </ul>
        <div>
          <Button variant="secondary" onClick={addSection}>
            Add section
          </Button>
        </div>
      </Panel>

      <Panel>
        <SectionTitle icon={<Ban size={20} />}>Excludes</SectionTitle>
        <FormField
          label="Paths never fetched"
          hint="One a line. The usual ones leave out the pages about players."
        >
          <TextArea rows={10} {...plain} {...input("excludes")} />
        </FormField>
      </Panel>

      <Panel>
        <SectionTitle icon={<Timer size={20} />}>Pace</SectionTitle>
        <div className="grid gap-3 sm:grid-cols-2">
          <FormField label="Pause between requests, in seconds">
            <TextInput type="number" required min={0} step="any" {...input("pause")} />
          </FormField>
          <FormField label="Most pages in one run">
            <TextInput type="number" required min={1} step={1} {...input("maxPages")} />
          </FormField>
        </div>
        <FormField
          label="User-Agent"
          hint="How the crawler names itself. Leave it empty for the usual one; you may add a contact address."
        >
          <TextInput {...plain} {...input("userAgent")} />
        </FormField>
        <details>
          <Summary>Advanced</Summary>
          <div className="mt-3 flex flex-col gap-3">
            <FormField
              label="Content element ids"
              hint="One a line, tried in order: the first one a page has holds its text. A page with none of them is read whole, without its menus."
            >
              <TextArea rows={3} {...plain} {...input("contentIds")} />
            </FormField>
            <FormField label="Cut at" hint="One a line. The text from such a line on is left out.">
              <TextArea rows={3} {...input("cutAt")} />
            </FormField>
            <FormField label="Remove" hint="One a line. Such a line is left out.">
              <TextArea rows={3} {...input("remove")} />
            </FormField>
          </div>
        </details>
      </Panel>

      {message && <Message>{message}</Message>}
      <div className="flex items-center gap-4">
        <Button type="submit" disabled={waiting}>
          Save source
        </Button>
        {/* There from the start, so that a screen reader hears it fill */}
        <span role="status">{saved && "Saved."}</span>
      </div>
    </form>
  );
}
