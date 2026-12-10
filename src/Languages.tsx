import { LANGUAGES, languageName } from "./model";
import { CloseIcon, PlusIcon } from "./icons";

/** The languages you speak, as removable chips, and a + menu to add one. */
export function LanguagePicker({ value, onChange }: { value: string[]; onChange: (codes: string[]) => void }) {
  const rest = LANGUAGES.filter(([code]) => !value.includes(code));
  return (
    <div className="langs">
      {value.map((code) => (
        <span className="lang" key={code}>
          {languageName(code)}
          {value.length > 1 && (
            <button aria-label={`Remove ${languageName(code)}`} title="Remove" onClick={() => onChange(value.filter((c) => c !== code))}>
              <CloseIcon size={11} />
            </button>
          )}
        </span>
      ))}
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
    </div>
  );
}
