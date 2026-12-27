// The language of the whole of skali, on the General page (ADR 0032).

import { ApiError, type SettingsChange } from "@skali/client";
import { Button, FormField, Panel, SectionTitle, Select } from "@skali/kit";
import { languageNames } from "@skali/kit/language";
import { Languages } from "lucide-react";
import { useState, type FormEvent } from "react";
import { client } from "./client";
import { generalTexts } from "./texts/general";

/**
 * Saves the choice and reloads the page, which is then drawn in that language; answers
 * why it was not saved, or null.
 */
export async function saveLanguage(
  update: (change: SettingsChange) => Promise<void>,
  language: string,
  reload: () => void,
): Promise<string | null> {
  try {
    await update({ language });
  } catch (error) {
    return error instanceof ApiError && error.reason === "language_unknown"
      ? generalTexts.unknownLanguage
      : generalTexts.languageSaveFailed;
  }
  reload();
  return null;
}

interface LanguageViewProps {
  chosen: string;
  /** Why the last save was not made, or null. */
  refusal: string | null;
  waiting: boolean;
  onChoose: (language: string) => void;
  onSave: (event: FormEvent<HTMLFormElement>) => void;
}

export function LanguageView(props: LanguageViewProps) {
  const { chosen, refusal, waiting, onChoose, onSave } = props;
  return (
    <Panel>
      <SectionTitle icon={<Languages size={20} />}>{generalTexts.language}</SectionTitle>
      <form onSubmit={onSave} className="flex flex-col gap-5">
        <div className="w-full max-w-sm">
          <FormField
            label={generalTexts.language}
            hint={generalTexts.languageHint}
            error={refusal ?? undefined}
          >
            <Select value={chosen} onChange={(event) => onChoose(event.target.value)}>
              {Object.entries(languageNames).map(([code, name]) => (
                <option key={code} value={code}>
                  {name}
                </option>
              ))}
            </Select>
          </FormField>
        </div>
        <div>
          <Button type="submit" aria-disabled={waiting}>
            {generalTexts.saveLanguage}
          </Button>
        </div>
      </form>
    </Panel>
  );
}

export function LanguageSettings({ inForce }: { inForce: string }) {
  const [chosen, setChosen] = useState(inForce);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    // Save can still be pressed while the language is saved
    if (waiting) {
      return;
    }
    setRefusal(null);
    setWaiting(true);
    const refused = await saveLanguage(client.updateSettings, chosen, () =>
      window.location.reload(),
    );
    // Saved, it stays waiting until the page is gone
    if (refused !== null) {
      setRefusal(refused);
      setWaiting(false);
    }
  }

  return (
    <LanguageView
      chosen={chosen}
      refusal={refusal}
      waiting={waiting}
      onChoose={(language) => {
        setChosen(language);
        setRefusal(null);
      }}
      onSave={(event) => void save(event)}
    />
  );
}
