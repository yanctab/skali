import { ApiError, type Client } from "@skali/client";
import {
  Button,
  FormField,
  Message,
  MessageSquareText,
  Panel,
  SectionTitle,
  TextArea,
  type TilePageProps,
} from "@skali/kit";
import { useEffect, useState, type FormEvent } from "react";
import { calendarTexts } from "../texts";
import { changes } from "./changes";

const SETTINGS = "/admin/weekend-post/settings";

/** The templates of the post's text, as the settings have them. */
export interface PostTemplates {
  post_template: string;
  line_template: string;
  day_template: string;
}

const fields = [
  {
    key: "post_template",
    reason: "post_placeholder_unknown",
    rows: 6,
    said: () => ({
      label: calendarTexts.postTemplate,
      hint: calendarTexts.postTemplateHint,
      refusal: calendarTexts.postTemplateRefused,
    }),
  },
  {
    key: "line_template",
    reason: "line_placeholder_unknown",
    rows: 2,
    said: () => ({
      label: calendarTexts.lineTemplate,
      hint: calendarTexts.lineTemplateHint,
      refusal: calendarTexts.lineTemplateRefused,
    }),
  },
  {
    key: "day_template",
    reason: "day_placeholder_unknown",
    rows: 2,
    said: () => ({
      label: calendarTexts.dayTemplate,
      hint: calendarTexts.dayTemplateHint,
      refusal: calendarTexts.dayTemplateRefused,
    }),
  },
] as const;

/**
 * Saves the templates that differ from `stored`, so that a default is not
 * stored; the server's reason when it refuses one, or null.
 */
export async function saveTemplates(
  client: Client,
  moduleId: string,
  stored: PostTemplates,
  templates: PostTemplates,
): Promise<string | null> {
  try {
    await client.writeModule(moduleId, "PUT", SETTINGS, changes(stored, templates));
    return null;
  } catch (error) {
    if (error instanceof ApiError && fields.some(({ reason }) => reason === error.reason)) {
      return error.reason;
    }
    throw error;
  }
}

interface TemplatesViewProps {
  templates: PostTemplates;
  saving: boolean;
  /** What a save said when it worked. */
  said: string | null;
  /** The reason a template was refused. */
  refused: string | null;
  /** What else went wrong, if anything. */
  failed: string | false;
  onChange: (templates: PostTemplates) => void;
  onSave: (event: FormEvent<HTMLFormElement>) => void;
}

export function TemplatesView(props: TemplatesViewProps) {
  const { templates, saving, said, refused, failed, onChange, onSave } = props;
  return (
    <form onSubmit={onSave} className="flex flex-col items-start gap-3">
      {fields.map(({ key, reason, rows, said: texts }) => {
        const { label, hint, refusal } = texts();
        return (
          <div key={key} className="self-stretch">
            <FormField label={label} hint={hint} error={refused === reason ? refusal : undefined}>
              <TextArea
                rows={rows}
                value={templates[key]}
                onChange={(event) => onChange({ ...templates, [key]: event.target.value })}
              />
            </FormField>
          </div>
        );
      })}
      {refused && <Message>{calendarTexts.templateRefused}</Message>}
      {failed && <Message>{failed}</Message>}
      <Button type="submit" aria-disabled={saving}>
        {calendarTexts.saveTemplates}
      </Button>
      <p role="status" className={said ? "" : "sr-only"}>
        {said}
      </p>
    </form>
  );
}

/** How the text of the weekend post is written. */
export function Templates({ client, moduleId }: Pick<TilePageProps, "client" | "moduleId">) {
  const [templates, setTemplates] = useState<PostTemplates | null>(null);
  // What the server has, which a save is compared with
  const [saved, setSaved] = useState<PostTemplates | null>(null);
  const [saving, setSaving] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [refused, setRefused] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | false>(false);

  useEffect(() => {
    client.readModule<PostTemplates>(moduleId, SETTINGS).then(
      // Only the templates: a save must not take the venues along
      ({ post_template, line_template, day_template }) => {
        const read = { post_template, line_template, day_template };
        setTemplates(read);
        setSaved(read);
      },
      () => setFailed(calendarTexts.templatesUnread),
    );
  }, [client, moduleId]);

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!templates || !saved) return;
    setSaid(null);
    setRefused(null);
    setFailed(false);
    setSaving(true);
    try {
      const reason = await saveTemplates(client, moduleId, saved, templates);
      setRefused(reason);
      if (!reason) {
        setSaved(templates);
        setSaid(calendarTexts.templatesSaved);
      }
    } catch {
      setFailed(calendarTexts.templatesNotSaved);
    }
    setSaving(false);
  }

  return (
    <Panel>
      <SectionTitle icon={<MessageSquareText size={20} />}>
        {calendarTexts.templatesTitle}
      </SectionTitle>
      {/* Not before they are read: saving empty boxes would replace them */}
      {templates ? (
        <TemplatesView
          templates={templates}
          saving={saving}
          said={said}
          refused={refused}
          failed={failed}
          onChange={(written) => {
            setTemplates(written);
            setSaid(null);
          }}
          onSave={save}
        />
      ) : (
        failed && <Message>{failed}</Message>
      )}
    </Panel>
  );
}
