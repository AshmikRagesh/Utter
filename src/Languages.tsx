import { LANGUAGES, PACK_LANGUAGES, SHARED_LANGUAGES, isShared, languageName, packMB, type Status } from "./model";
import { CheckIcon, CloseIcon, PlusIcon } from "./icons";

/** The languages you speak, as removable chips, and a + menu to add one. */
export function LanguagePicker({ value, onChange }: { value: string[]; onChange: (codes: string[]) => void }) {
  const rest = LANGUAGES.filter(([code]) => !value.includes(code));
  return (
    <div className="langs">
      {value.length === 0 && <span className="lang any">Any language</span>}
      {value.map((code) => (
        <span className="lang" key={code}>
          {languageName(code)}
          <button aria-label={`Remove ${languageName(code)}`} title="Remove" onClick={() => onChange(value.filter((c) => c !== code))}>
            <CloseIcon size={11} />
          </button>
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

/** Download progress of language packs, by language. */
export type PackDownloads = Record<string, number>;

/** One line per language you speak that has a pack: what it's for, and a
 *  download button, its progress, or a check once it's on this Mac. */
export function PackRows(props: { status: Status; downloads: PackDownloads; onDownload: (code: string) => void }) {
  const { status, downloads, onDownload } = props;
  const codes = status.languages.filter((c) => PACK_LANGUAGES.includes(c));
  if (codes.length === 0) return null;
  return (
    <ul className="packs">
      {codes.map((code) => {
        const name = languageName(code);
        const installed = status.packs.includes(code);
        const progress = packProgress(code, downloads);
        return (
          <li key={code} className={installed ? "installed" : ""}>
            <div className="pack-text">
              <h4>{name} language pack</h4>
              <p>{installed ? `${name} is written down by a model trained on Indian speech.` : packBlurb(code)}</p>
            </div>
            {installed ? (
              <span className="granted">
                <CheckIcon size={13} strokeWidth={2.5} /> Ready
              </span>
            ) : (
              <PackAction code={code} progress={progress} onDownload={onDownload} />
            )}
          </li>
        );
      })}
    </ul>
  );
}

/** Why to get `code`'s pack, for someone who hasn't. */
export function packBlurb(code: string): string {
  const shared = isShared(code)
    ? ` One download for Bodo, Dogri, Konkani, Kashmiri, Maithili, Manipuri, Nepali, Sanskrit, Santali and Sindhi.`
    : "";
  const script = code === "sd" ? " Sindhi is written in Devanagari." : "";
  return `The standard model gets most ${languageName(code)} wrong. This one, trained on Indian speech, gets it right.${shared}${script} ${packMB(code)} MB, runs on this Mac.`;
}

/** How far `code`'s pack has downloaded. Languages sharing a pack share
 *  its download. */
export function packProgress(code: string, downloads: PackDownloads): number | undefined {
  if (downloads[code] !== undefined || !isShared(code)) return downloads[code];
  return SHARED_LANGUAGES.map((c) => downloads[c]).find((p) => p !== undefined);
}

/** Download button, or its progress. */
export function PackAction(props: { code: string; progress: number | undefined; onDownload: (code: string) => void }) {
  const { code, progress, onDownload } = props;
  return progress !== undefined ? (
    <PackProgress value={progress} />
  ) : (
    <button className="btn primary" onClick={() => onDownload(code)}>
      Download
    </button>
  );
}

function PackProgress({ value }: { value: number }) {
  return (
    <div className="progress" role="progressbar" aria-valuenow={Math.round(value * 100)} aria-valuemin={0} aria-valuemax={100}>
      <div className="progress-track">
        <span style={{ width: `${value * 100}%` }} />
      </div>
      <span className="progress-pct">{Math.round(value * 100)}%</span>
    </div>
  );
}
