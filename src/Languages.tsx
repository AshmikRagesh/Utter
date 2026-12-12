import { AUTOMATIC, LANGUAGES, languageName } from "./model";
import { CloseIcon, PlusIcon } from "./icons";

/** Languages you added on top of the automatic ones, as removable chips,
 *  and a + menu with the languages Automatic doesn't cover. */
export function LanguagePicker({ value, onChange }: { value: string[]; onChange: (codes: string[]) => void }) {
  const rest = LANGUAGES.filter(([code]) => !AUTOMATIC.includes(code) && !value.includes(code));
  return (
    <div className="langs">
      <span className="lang auto" title="English and nine Indian languages, with no setup">
        Automatic
      </span>
      {value.map((code) => (
        <span className="lang" key={code}>
          {languageName(code)}
          <button aria-label={`Remove ${languageName(code)}`} title="Remove" onClick={() => onChange(value.filter((c) => c !== code))}>
            <CloseIcon size={11} />
          </button>
        </span>
      ))}
      {rest.length > 0 && (
        <label className="lang-add" title="Add a language">
          <PlusIcon size={13} />
          <select value="" onChange={(e) => e.target.value && onChange([...value, e.target.value])} aria-label="Add a language">
            <option value="" disabled>
              Add a language
            </option>
            {rest.map(([code, label]) => (
              <option key={code} value={code}>
                {label}
              </option>
            ))}
          </select>
        </label>
      )}
    </div>
  );
}

/** What the Languages row says. */
export function languagesBody(automatic: string): string {
  return `Utter hears English, ${automatic} on its own. Speak another Indian language? Add it here.`;
}
