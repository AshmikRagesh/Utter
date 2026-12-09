import { useState } from "react";
import { parseWords, type Replacement } from "./model";
import { ArrowRightIcon, BookIcon, CloseIcon, PlusIcon } from "./icons";

const EXAMPLES = ["Kubernetes", "Figma", "Priya", "Q3 OKRs"];

type Props = {
  vocabulary: string;
  onChange: (v: string) => void;
  replacements: Replacement[];
  onReplacements: (r: Replacement[]) => void;
};

export function Dictionary({ vocabulary, onChange, replacements, onReplacements }: Props) {
  const words = parseWords(vocabulary);
  const [draft, setDraft] = useState("");
  const [added, setAdded] = useState<string | null>(null);

  const add = () => {
    const incoming = parseWords(draft);
    if (!incoming.length) return;
    onChange(parseWords([...words, ...incoming].join(",")).join(", "));
    setAdded(incoming[incoming.length - 1].toLowerCase());
    setDraft("");
  };

  const remove = (word: string) => onChange(words.filter((w) => w !== word).join(", "));

  return (
    <div className="narrow">
      <header className="page-head">
        <h1>Dictionary</h1>
        <p className="page-sub">Names, brands and jargon you use, so Utter spells them right every time.</p>
      </header>

      <form
        className="add-word"
        onSubmit={(e) => {
          e.preventDefault();
          add();
        }}
      >
        <input
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          placeholder="Add a word or name"
          aria-label="New word"
          spellCheck={false}
          autoFocus
        />
        <button className="btn primary" type="submit" disabled={!draft.trim()}>
          <PlusIcon size={14} strokeWidth={2.25} />
          Add
        </button>
      </form>
      <p className="hint">Separate several with commas. Short lists work best.</p>

      {words.length === 0 ? (
        <div className="empty">
          <div className="empty-art icon" aria-hidden>
            <BookIcon size={22} />
          </div>
          <h3>Your dictionary is empty</h3>
          <p>Add the words Utter gets wrong, like</p>
          <div className="chips ghost" aria-hidden>
            {EXAMPLES.map((w) => (
              <span className="chip" key={w}>
                {w}
              </span>
            ))}
          </div>
        </div>
      ) : (
        <section className="card words">
          <div className="words-head">
            <h2>Your words</h2>
            <span className="count">{words.length}</span>
          </div>
          <ul className="chips">
            {words.map((w) => (
              <li key={w.toLowerCase()} className={`chip${added === w.toLowerCase() ? " new" : ""}`}>
                <span>{w}</span>
                <button aria-label={`Remove ${w}`} onClick={() => remove(w)}>
                  <CloseIcon size={12} strokeWidth={2.25} />
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      <Replacements value={replacements} onChange={onReplacements} />
    </div>
  );
}

/** Corrections: when Utter writes one thing, write another. For words it
 *  keeps getting wrong in the same way, in any language. */
function Replacements({ value, onChange }: { value: Replacement[]; onChange: (r: Replacement[]) => void }) {
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const add = () => {
    if (!from.trim()) return;
    const rest = value.filter((r) => r.from.trim().toLowerCase() !== from.trim().toLowerCase());
    onChange([...rest, { from: from.trim(), to: to.trim() }]);
    setFrom("");
    setTo("");
  };
  return (
    <section className="replacements">
      <header className="page-head small">
        <h2>Corrections</h2>
        <p className="page-sub">When Utter writes something wrong the same way every time, fix it here. Whole words only, any language.</p>
      </header>
      <form
        className="add-word replace-form"
        onSubmit={(e) => {
          e.preventDefault();
          add();
        }}
      >
        <input value={from} onChange={(e) => setFrom(e.target.value)} placeholder="When Utter writes" aria-label="When Utter writes" spellCheck={false} />
        <ArrowRightIcon size={16} className="replace-arrow" aria-hidden />
        <input value={to} onChange={(e) => setTo(e.target.value)} placeholder="Write this instead" aria-label="Write this instead" spellCheck={false} />
        <button className="btn primary" type="submit" disabled={!from.trim()}>
          <PlusIcon size={14} strokeWidth={2.25} />
          Add
        </button>
      </form>
      <p className="hint">Leave the second box empty to remove a word, like a filler you always say.</p>
      {value.length > 0 && (
        <ul className="card replace-list">
          {value.map((r) => (
            <li key={r.from.toLowerCase()}>
              <span className="replace-from">{r.from}</span>
              <ArrowRightIcon size={14} className="replace-arrow" aria-hidden />
              <span className="replace-to">{r.to || <em>nothing</em>}</span>
              <button className="icon-btn" aria-label={`Remove the correction for ${r.from}`} onClick={() => onChange(value.filter((x) => x !== r))}>
                <CloseIcon size={13} strokeWidth={2.25} />
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
