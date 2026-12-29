import { ApiError, type Client } from "@skali/client";
import { FormField, Hint, Message, SectionTitle, Select, Switch, TextInput } from "@skali/kit";
import type { ReactNode } from "react";
import { calendarTexts, fontNames } from "../texts";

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

const colourRefused = () => calendarTexts.colourRefused;

/** Why a look is refused, by the server's reason: at which field, and in words. */
const refusals: Record<string, { field: keyof Look; said: () => string }> = {
  invalid_colour_colour1: { field: "colour1", said: colourRefused },
  invalid_colour_colour2: { field: "colour2", said: colourRefused },
  invalid_colour_text: { field: "text_colour", said: colourRefused },
  invalid_colour_panel: { field: "panel_colour", said: colourRefused },
  area_out_of_bounds: { field: "area_left", said: () => calendarTexts.areaRefused },
  font_unknown: { field: "font", said: () => calendarTexts.fontRefused },
  panel_opacity_out_of_range: {
    field: "panel_opacity",
    said: () => calendarTexts.opacityRefused,
  },
  opponent_weight_unknown: { field: "opponent_weight", said: () => calendarTexts.weightRefused },
  row_spacing_out_of_range: { field: "row_spacing", said: () => calendarTexts.rowSpacingRefused },
  heading_size_out_of_range: {
    field: "heading_size",
    said: () => calendarTexts.headingSizeRefused,
  },
  date_weight_unknown: { field: "date_weight", said: () => calendarTexts.weightRefused },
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
  return refusals[reason ?? ""]?.said();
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

const weights = () => [
  ["regular", calendarTexts.weightRegular],
  ["semibold", calendarTexts.weightSemibold],
  ["bold", calendarTexts.weightBold],
];

interface LookFieldsProps {
  look: Look;
  /** The reason a save was refused. */
  refused: string | null;
  onChange: (look: Look) => void;
}

export function LookFields({ look, refused, onChange }: LookFieldsProps) {
  const refusal = refusals[refused ?? ""];
  const error = (field: keyof Look) => (refusal?.field === field ? refusal.said() : undefined);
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
          label={calendarTexts.autoAdjust}
          checked={look.auto_adjust}
          onChange={(event) => onChange({ ...look, auto_adjust: event.target.checked })}
        />
        {!byHand && refusal && standard.includes(refusal.field) && (
          <Message>{calendarTexts.hiddenRefused}</Message>
        )}
        {look.auto_adjust && <Hint>{calendarTexts.autoAdjustHint}</Hint>}
      </div>
      {byHand && (
        <Group title={calendarTexts.areaTitle}>
          <p className="text-muted">{calendarTexts.areaLead}</p>
          {number("area_left", calendarTexts.areaLeft, 0, 100)}
          {number("area_top", calendarTexts.areaTop, 0, 100)}
          {number("area_width", calendarTexts.areaWidth, 0, 100)}
          {number("area_height", calendarTexts.areaHeight, 0, 100)}
        </Group>
      )}
      <Group title={calendarTexts.textGroup}>
        {choice(
          "font",
          calendarTexts.font,
          fontNames.map((font) => [font, font]),
        )}
        {colour("text_colour", calendarTexts.textColour, calendarTexts.textColourHint)}
        {byHand && (
          <>
            {choice("opponent_weight", calendarTexts.opponentWeight, weights())}
            {choice("date_weight", calendarTexts.dateWeight, weights())}
            {number(
              "heading_size",
              calendarTexts.headingSize,
              80,
              200,
              calendarTexts.headingSizeHint,
            )}
            {number("row_spacing", calendarTexts.rowSpacing, 90, 300, calendarTexts.rowSpacingHint)}
          </>
        )}
      </Group>
      <Group title={calendarTexts.chipsTitle}>
        <FormField label={calendarTexts.teamPrefixes} hint={calendarTexts.teamPrefixesHint}>
          <TextInput {...bind("team_prefixes")} />
        </FormField>
        {colour("colour1", calendarTexts.colour1)}
        {colour("colour2", calendarTexts.colour2, calendarTexts.colour2Hint)}
      </Group>
      <Group title={calendarTexts.behindTitle}>
        {colour("panel_colour", calendarTexts.behindColour)}
        {number(
          "panel_opacity",
          calendarTexts.behindOpacity,
          0,
          100,
          calendarTexts.behindOpacityHint,
        )}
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
