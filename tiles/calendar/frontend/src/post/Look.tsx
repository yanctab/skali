import { ApiError, type Client } from "@skali/client";
import { FormField, Hint, Message, SectionTitle, Select, Switch, TextInput } from "@skali/kit";
import type { ReactNode } from "react";

export const LOOK = "/admin/weekend-post/look";

/** A number as the server gives it, or as it is typed. */
type Written = number | string;

/** The look of the picture, as the look routes have it. */
export interface Look {
  area_left: Written;
  area_top: Written;
  area_width: Written;
  area_height: Written;
  font: string;
  colour1: string;
  colour2: string;
  text_colour: string;
  team_prefixes: string;
  panel_colour: string;
  panel_opacity: Written;
  opponent_weight: string;
  row_spacing: Written;
  heading_size: Written;
  date_weight: string;
  /** Whether the standard layout is used, set by the number of games. */
  auto_adjust: boolean;
}

/** A field of the look that is typed or chosen. */
type Field = Exclude<keyof Look, "auto_adjust">;

const colourRefusal = "Write the colour as # and six digits or letters a to f.";

/** Why a look is refused, by the server's reason: at which field, and in words. */
const refusals: Record<string, { field: keyof Look; said: string }> = {
  invalid_colour_colour1: { field: "colour1", said: colourRefusal },
  invalid_colour_colour2: { field: "colour2", said: colourRefusal },
  invalid_colour_text: { field: "text_colour", said: colourRefusal },
  invalid_colour_panel: { field: "panel_colour", said: colourRefusal },
  area_out_of_bounds: {
    field: "area_left",
    said: "The area has to be inside the picture: left and width, and top and height, come to at most 100.",
  },
  font_unknown: { field: "font", said: "Choose one of the fonts in the list." },
  panel_opacity_out_of_range: { field: "panel_opacity", said: "Write a number from 0 to 100." },
  opponent_weight_unknown: { field: "opponent_weight", said: "Choose a weight in the list." },
  row_spacing_out_of_range: { field: "row_spacing", said: "Write a whole number from 90 to 300." },
  heading_size_out_of_range: {
    field: "heading_size",
    said: "Write a whole number from 80 to 200.",
  },
  date_weight_unknown: { field: "date_weight", said: "Choose a weight in the list." },
};

/** The fields the standard layout sets, hidden while the switch is on. */
const standard: (keyof Look)[] = [
  "area_left",
  "area_top",
  "area_width",
  "area_height",
  "opponent_weight",
  "date_weight",
  "heading_size",
  "row_spacing",
];

/** What a refusal says, if the reason is one of a look. */
export function refusalText(reason: string | null): string | undefined {
  return refusals[reason ?? ""]?.said;
}

/**
 * Saves the look. `refused` is the server's reason when it refuses a field, and
 * `sample` why the saved look has no new sample; each is null otherwise.
 */
export async function saveLook(client: Client, moduleId: string, look: Look) {
  try {
    const answer = await client.putModule<{ sample_refused: string | null }>(moduleId, LOOK, look);
    return { refused: null, sample: answer.sample_refused };
  } catch (error) {
    if (error instanceof ApiError && refusalText(error.reason)) {
      return { refused: error.reason, sample: null };
    }
    throw error;
  }
}

const fonts = ["Inter", "Montserrat", "Oswald", "Roboto Condensed", "Bebas Neue", "Titillium Web"];
const weights = [
  ["regular", "Regular"],
  ["semibold", "Semibold"],
  ["bold", "Bold"],
];

interface LookFieldsProps {
  look: Look;
  /** The reason a save was refused. */
  refused: string | null;
  onChange: (look: Look) => void;
}

export function LookFields({ look, refused, onChange }: LookFieldsProps) {
  const refusal = refusals[refused ?? ""];
  const error = (field: keyof Look) => (refusal?.field === field ? refusal.said : undefined);
  const bind = (field: Field) => ({
    value: look[field],
    onChange: (event: { target: { value: string } }) =>
      onChange({ ...look, [field]: event.target.value }),
  });

  const number = (field: Field, label: string, min: number, max: number, hint?: string) => (
    <FormField label={label} hint={hint} error={error(field)}>
      <TextInput type="number" min={min} max={max} step="any" {...bind(field)} />
    </FormField>
  );
  const colour = (field: Field, label: string, hint?: string) => (
    <FormField label={label} hint={hint} error={error(field)}>
      <TextInput maxLength={7} spellCheck={false} autoCapitalize="none" {...bind(field)} />
    </FormField>
  );
  const choice = (field: Field, label: string, options: string[][]) => (
    <FormField label={label} error={error(field)}>
      <Select {...bind(field)}>
        {options.map(([value, said]) => (
          <option key={value} value={value}>
            {said}
          </option>
        ))}
      </Select>
    </FormField>
  );

  // The standard layout sets what is hidden while it is on
  const byHand = !look.auto_adjust;

  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-col gap-1">
        <Switch
          label="Adjust to the number of games"
          checked={look.auto_adjust}
          onChange={(event) => onChange({ ...look, auto_adjust: event.target.checked })}
        />
        {!byHand && refusal && standard.includes(refusal.field) && (
          <Message>
            A hidden field has a value that is not valid. Turn the switch off to correct it.
          </Message>
        )}
        {look.auto_adjust && (
          <Hint>
            Upload a square background with the right side free from 44 % across: the games are
            written there. Your own headline and logo go on the left and in the top-left corner.
          </Hint>
        )}
      </div>
      {byHand && (
        <Group title="List area">
          <p className="text-muted">Where the games are written, in percent of the picture.</p>
          {number("area_left", "Left", 0, 100)}
          {number("area_top", "Top", 0, 100)}
          {number("area_width", "Width", 0, 100)}
          {number("area_height", "Height", 0, 100)}
        </Group>
      )}
      <Group title="Text">
        {choice(
          "font",
          "Font",
          fonts.map((font) => [font, font]),
        )}
        {colour("text_colour", "Text colour", "Headings, times and opponents.")}
        {byHand && (
          <>
            {choice("opponent_weight", "Opponent weight", weights)}
            {choice("date_weight", "Date weight", weights)}
            {number("heading_size", "Heading size", 80, 200, "Percent of the usual size.")}
            {number("row_spacing", "Row spacing", 90, 300, "Percent of the usual height.")}
          </>
        )}
      </Group>
      <Group title="Team chips">
        <FormField label="Teams starting with … get colour 1" hint="Comma-separated, like F, D.">
          <TextInput {...bind("team_prefixes")} />
        </FormField>
        {colour("colour1", "Colour 1")}
        {colour("colour2", "Colour 2", "Every other team.")}
      </Group>
      <Group title="Panel behind the list">
        {colour("panel_colour", "Panel colour")}
        {number("panel_opacity", "Panel opacity", 0, 100, "Percent. 0 is no panel.")}
      </Group>
    </div>
  );
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-3">
      <SectionTitle as="h3">{title}</SectionTitle>
      <div className="flex flex-col gap-3">{children}</div>
    </section>
  );
}
