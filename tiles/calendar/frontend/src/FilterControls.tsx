import { Checkbox, FormField, Hint, MultiSelect, Select, Switch } from "@skali/kit";
import type { ReactNode } from "react";
import type { Filter, Kind, Origin, Season } from "./query";
import { kindNames } from "./schedule";

const originNames: Record<Origin, string> = { svenskalag: "Svenskalag", manual: "Skali" };

interface FilterControlsProps {
  filter: Filter;
  /** The names there are to pick from. */
  teams: string[];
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
  seasons,
  kinds = Object.keys(kindNames) as Kind[],
  clubSwitch = true,
  onChange,
}: FilterControlsProps) {
  const change = (part: Partial<Filter>) => onChange({ ...filter, ...part });
  return (
    // As wide as the panel, so that the teams' dropdown has room for its names
    <div className="flex flex-col gap-5 self-stretch">
      <Hint>Where nothing is picked, everything is listed.</Hint>
      {teams.length > 0 && (
        <MultiSelect
          label="Teams"
          empty="All teams"
          options={teams}
          picked={filter.teams}
          onPick={(teams) => change({ teams })}
        />
      )}
      <div className="max-w-xs">
        <FormField label="Season">
          <Select
            value={filter.season}
            onChange={(event) => change({ season: event.target.value })}
          >
            <option value="">All seasons</option>
            {seasons.map(({ name }) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </Select>
        </FormField>
      </div>
      <Choices
        legend="Kinds"
        options={kinds.map((kind) => [kind, kindNames[kind]])}
        picked={filter.kinds}
        onPick={(kinds) => change({ kinds })}
      />
      <Choices
        legend="Added in"
        options={Object.entries(originNames) as [Origin, string][]}
        picked={filter.origins}
        onPick={(origins) => change({ origins })}
      />
      {clubSwitch && (
        <Switch
          label="Show club events"
          checked={filter.club}
          onChange={(event) => change({ club: event.target.checked })}
        />
      )}
    </div>
  );
}

interface TeamPickerProps {
  /** The names there are to pick from; null until they are read. */
  teams: string[] | null;
  picked: string[];
  onPick: (picked: string[]) => void;
}

/** The teams of a calendar that is about teams: always in view. */
export function TeamPicker({ teams, picked, onPick }: TeamPickerProps) {
  if (teams?.length === 0) return <p>There are no teams in the calendar yet.</p>;
  return (
    <MultiSelect
      label="Teams"
      empty="Pick teams"
      options={teams ?? []}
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
