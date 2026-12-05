import { useState } from "react";
import { parseWords } from "./model";
import { BookIcon, CloseIcon, PlusIcon } from "./icons";

const EXAMPLES = ["Kubernetes", "Figma", "Priya", "Q3 OKRs"];

export function Dictionary({ vocabulary, onChange }: { vocabulary: string; onChange: (v: string) => void }) {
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
    </div>
  );
}
