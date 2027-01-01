import { Checkbox, CoachChips, FormField, Hint, MultiSelect, Select, Switch } from "@skali/kit";
import type { ReactNode } from "react";
import { isGroup, type Coach, type Filter, type Kind, type Season } from "./query";
import { kindName, kinds as everyKind, type TeamColours } from "./schedule";
import type { Reviewing } from "./ReviewList";
import { calendarTexts } from "./texts";

interface FilterControlsProps {
  filter: Filter;
  /** The names there are to pick from. */
  teams: string[];
  colours?: TeamColours;
  seasons: Season[];
  /** The kinds there are to pick from; every kind without it. */
  kinds?: Kind[];
  /** Whether club events can be left out. */
  clubSwitch?: boolean;
  onChange: (filter: Filter) => void;
}

/** The controls that say what the calendar lists. A change takes effect at once. */
export function FilterControls({
  filter,
  teams,
  colours,
  seasons,
  kinds = [...everyKind],
  clubSwitch = true,
  onChange,
}: FilterControlsProps) {
  const change = (part: Partial<Filter>) => onChange({ ...filter, ...part });
  return (
    // As wide as the panel, so that the teams' dropdown has room for its names
    <div className="flex flex-col gap-5 self-stretch">
      <Hint>{calendarTexts.filtersHint}</Hint>
      {teams.length > 0 && (
        <MultiSelect
          label={calendarTexts.teams}
          empty={calendarTexts.allTeams}
          options={teams}
          colours={colours}
          picked={filter.teams}
          onPick={(teams) => change({ teams })}
        />
      )}
      <div className="max-w-xs">
        <FormField label={calendarTexts.season}>
          <Select
            value={filter.season}
            onChange={(event) => change({ season: event.target.value })}
          >
            <option value="">{calendarTexts.allSeasons}</option>
            {seasons.map(({ name }) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </Select>
        </FormField>
      </div>
      <Choices
        legend={calendarTexts.kinds}
        options={kinds.map((kind) => [kind, kindName(kind)])}
        picked={filter.kinds}
        onPick={(kinds) => change({ kinds })}
      />
      <Choices
        legend={calendarTexts.addedIn}
        options={[
          ["svenskalag", calendarTexts.svenskalag],
          ["manual", calendarTexts.skali],
        ]}
        picked={filter.origins}
        onPick={(origins) => change({ origins })}
      />
      {clubSwitch && (
        <Switch
          label={calendarTexts.showClubEvents}
          checked={filter.club}
          onChange={(event) => change({ club: event.target.checked })}
        />
      )}
    </div>
  );
}

interface SchedulePicksProps {
  filter: Filter;
  /** The coaches there are to pick from; none for a visitor. */
  coaches: Coach[];
  /** Set for those who follow requests: the handler and coaches. */
  showRequests?: boolean;
  /** The handler's boxes; none to others. */
  review?: Reviewing;
  onReview?: (review: Reviewing) => void;
  onChange: (filter: Filter) => void;
}

/** Whose games the game schedule checks and which it lists, always in view. */
export function SchedulePicks(props: SchedulePicksProps) {
  const { filter, coaches, showRequests, review, onReview, onChange } = props;
  const change = (part: Partial<Filter>) => onChange({ ...filter, ...part });
  return (
    <div className="flex flex-col gap-3">
      {coaches.length > 0 && (
        <CoachChips
          label={calendarTexts.coaches}
          options={coaches.map(({ name }) => name)}
          picked={filter.coaches}
          onPick={(picked) => change({ coaches: picked })}
        />
      )}
      <div className="flex flex-wrap gap-x-5">
        <Checkbox
          label={calendarTexts.clashes}
          checked={filter.clashes}
          onChange={(event) => change({ clashes: event.target.checked })}
        />
        <Checkbox
          label={calendarTexts.otherHalls}
          checked={filter.otherHalls}
          onChange={(event) => change({ otherHalls: event.target.checked })}
        />
        {showRequests && (
          <Checkbox
            label={calendarTexts.requests}
            checked={filter.requests ?? false}
            onChange={(event) => change({ requests: event.target.checked })}
          />
        )}
        {review && (
          <>
            <Checkbox
              label={calendarTexts.toReview}
              checked={review.toReview}
              onChange={(event) => onReview?.({ ...review, toReview: event.target.checked })}
            />
            <Checkbox
              label={calendarTexts.removedGames}
              checked={review.removed}
              onChange={(event) => onReview?.({ ...review, removed: event.target.checked })}
            />
          </>
        )}
        {isGroup(filter) && (
          <Checkbox
            label={calendarTexts.noCoach}
            checked={filter.noCoach ?? false}
            onChange={(event) => change({ noCoach: event.target.checked })}
          />
        )}
      </div>
    </div>
  );
}

interface TeamPickerProps {
  /** The names there are to pick from; null until they are read. */
  teams: string[] | null;
  colours?: TeamColours;
  picked: string[];
  onPick: (picked: string[]) => void;
  /** Where nothing picked lists all teams, rather than asks for one. */
  all?: boolean;
}

/** The team dropdown at the top of a calendar, always in view. */
export function TeamPicker({ teams, colours, picked, onPick, all }: TeamPickerProps) {
  if (teams?.length === 0) return <p>{calendarTexts.noTeams}</p>;
  return (
    <MultiSelect
      label={calendarTexts.teams}
      empty={all ? calendarTexts.allTeams : calendarTexts.pickTeams}
      options={teams ?? []}
      colours={colours}
      picked={picked}
      onPick={onPick}
    />
  );
}

interface ChoicesProps<T extends string> {
  legend: ReactNode;
  /** Each value with its name. */
  options: [T, string][];
  picked: T[];
  onPick: (picked: T[]) => void;
}

/** Several of a few, each with its own box. */
function Choices<T extends string>({ legend, options, picked, onPick }: ChoicesProps<T>) {
  return (
    <fieldset className="flex flex-wrap gap-x-5 gap-y-2">
      <legend className="mb-2 font-semibold">{legend}</legend>
      {options.map(([value, name]) => (
        <Checkbox
          key={value}
          label={name}
          checked={picked.includes(value)}
          onChange={(event) =>
            onPick(
              event.target.checked ? [...picked, value] : picked.filter((other) => other !== value),
            )
          }
        />
      ))}
    </fieldset>
  );
}
