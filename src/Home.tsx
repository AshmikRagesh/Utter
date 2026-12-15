import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { call } from "./api";
import { LanguagePicker, languagesBody } from "./Languages";
import {
  automaticNames,
  computeStats,
  compact,
  dayKey,
  dayLabel,
  duration,
  fnConflict,
  keyLabel,
  setupNeeded as needsSetup,
  timeLabel,
  TYPING_WPM,
  type Entry,
  type Stats,
  type Status,
  usesFn,
} from "./model";
import {
  CheckIcon,
  ChipIcon,
  CloseIcon,
  CopyIcon,
  AccessibilityIcon,
  GaugeIcon,
  StreakFlame,
  WaveIcon,
  GlobeIcon,
  MicIcon,
  SearchIcon,
  TrashIcon,
} from "./icons";

type Props = {
  status: Status;
  history: Entry[];
  download: number | null;
  downloadError: string | null;
  onDownload: () => void;
  onLanguages: (codes: string[]) => void;
  onRemove: (entry: Entry) => void;
};

const TIP_KEY = "utter.tip.dismissed";

export function Home(props: Props) {
  const { status, history, onRemove } = props;
  // Lifetime totals: clearing history doesn't reset them.
  const stats = useMemo(() => computeStats(status.tally), [status.tally]);
  const [tipOpen, setTipOpen] = useState(() => localStorage.getItem(TIP_KEY) !== "1");
  const setupNeeded = needsSetup(status);
  const talkKey = keyLabel(status);
  const name = status.user_name;
  const greeting =
    history.length === 0 && setupNeeded
      ? `Welcome to Utter${name ? `, ${name}` : ""}`
      : `Welcome back${name ? `, ${name}` : ""}`;

  const closeTip = () => {
    localStorage.setItem(TIP_KEY, "1");
    setTipOpen(false);
  };

  return (
    <>
      <header className="page-head">
        <h1>{greeting}</h1>
      </header>
      <div className="home-grid">
        <div className="home-main">
          {setupNeeded ? (
            <Setup {...props} />
          ) : (
            <Collapse open={tipOpen}>
              <Tip status={status} onClose={closeTip} />
            </Collapse>
          )}
          <Dictations history={history} talkKey={talkKey} onRemove={onRemove} />
        </div>
        <aside className="home-side" aria-label="Your stats">
          <StatsCard stats={stats} />
          <WeekChart week={stats.week} lastWeekWords={stats.lastWeekWords} />
        </aside>
      </div>
    </>
  );
}

/** Animates its child's height away when closed. */
function Collapse({ open, children }: { open: boolean; children: ReactNode }) {
  const [gone, setGone] = useState(!open);
  useEffect(() => {
    if (open) setGone(false);
  }, [open]);
  if (gone) return null;
  return (
    <div className={`collapse${open ? "" : " closed"}`} onTransitionEnd={() => !open && setGone(true)}>
      <div>{children}</div>
    </div>
  );
}

function Tip({ status, onClose }: { status: Status; onClose: () => void }) {
  const { talk, hands_free, cancel } = status.shortcuts;
  const talkKey = talk.label;
  return (
    <section className="tip">
      <div className="tip-visual" aria-hidden>
        <KeyCap label={talkKey} />
        <span className="tip-wave">
          {Array.from({ length: 7 }, (_, i) => (
            <span key={i} style={{ animationDelay: `${i * 70}ms` }} />
          ))}
        </span>
      </div>
      <div className="tip-text">
        <h2>Hold {talkKey} to talk anywhere</h2>
        <p>Speak, let go, and your words appear wherever your cursor is.</p>
        <ul className="tip-keys">
          <li>
            {hands_free ? (
              <kbd>{hands_free.label}</kbd>
            ) : (
              <>
                <kbd>{talkKey}</kbd>
                <kbd>{talkKey}</kbd>
              </>
            )}
            <span>{hands_free ? "Hands-free" : "Double-tap for hands-free"}</span>
          </li>
          <li>
            <kbd>{cancel.code === 53 && cancel.mods === 0 ? "esc" : cancel.label}</kbd>
            <span>Cancel</span>
          </li>
        </ul>
      </div>
      <button className="icon-btn tip-close" aria-label="Hide this tip" onClick={onClose}>
        <CloseIcon size={15} />
      </button>
    </section>
  );
}

/** A big keycap: "fn", "B", or a modifier glyph with "right" above it. */
function KeyCap({ label }: { label: string }) {
  const sided = /^(left|right) /.exec(label);
  const [side, glyph] = sided ? [sided[1], label.slice(sided[0].length)] : ["", label];
  return (
    <span className={`tip-key${side ? " has-side" : ""}${glyph.length > 1 ? " word" : ""}`}>
      {side && <small>{side}</small>}
      {glyph}
    </span>
  );
}

const COUNT_WORDS = ["", "One", "Two", "Three", "Four", "Five", "Six"];

type Step = {
  key: string;
  done: boolean;
  Icon: typeof GlobeIcon;
  title: string;
  body: string;
  action?: ReactNode;
  /** Shown under the text, and kept open once the step is done (so you can
   *  add a second language after the first). */
  extra?: ReactNode;
};

function Setup({ status, download, downloadError, onDownload, onLanguages }: Props) {
  const mic = status.microphone;
  const talkKey = keyLabel(status);
  const conflict = fnConflict(status);
  const steps: Step[] = [
    {
      key: "model",
      done: status.model_downloaded,
      Icon: ChipIcon,
      title: download !== null ? "Getting Utter ready" : "Get Utter ready",
      body:
        download !== null
          ? status.model_ready
            ? "You can start talking now. Smart formatting, which tidies punctuation and lists, is still downloading."
            : "Downloading the speech models for English and all 22 Indian languages, once. After this, everything runs on this Mac, offline."
          : (downloadError ?? "The speech models couldn't download. Check your internet connection and try again."),
      action:
        download !== null ? (
          <div className="progress" role="progressbar" aria-valuenow={Math.round(download * 100)} aria-valuemin={0} aria-valuemax={100}>
            <div className="progress-track">
              <span style={{ width: `${download * 100}%` }} />
            </div>
            <span className="progress-pct">{Math.round(download * 100)}%</span>
          </div>
        ) : (
          <button className="btn primary" onClick={onDownload}>
            Try again
          </button>
        ),
    },
    {
      key: "languages",
      done: true,
      Icon: GlobeIcon,
      title: "The languages you speak",
      body: languagesBody(automaticNames()),
      extra: <LanguagePicker value={status.added_languages} onChange={onLanguages} />,
    },
    {
      key: "mic",
      done: mic === "allowed",
      Icon: MicIcon,
      title: "Allow the microphone",
      body:
        mic === "denied"
          ? "Microphone access is off. In System Settings, switch on Utter, then come back."
          : `So Utter can hear you. It only listens while you hold ${talkKey}.`,
      action: (
        <button className={`btn${mic === "denied" ? "" : " primary"}`} onClick={() => call("allow_microphone")}>
          {mic === "denied" ? "Open Settings" : "Allow"}
        </button>
      ),
    },
    {
      key: "ax",
      done: status.accessibility,
      Icon: AccessibilityIcon,
      title: "Turn on Accessibility",
      body: `So ${talkKey} works in every app and Utter can paste for you. Switch on Utter in the list; if it isn't there, click + and choose it from Applications.`,
      action: (
        <button className="btn" onClick={() => call("open_accessibility_settings")}>
          Open Settings
        </button>
      ),
    },
  ];
  if (usesFn(status)) {
    steps.push({
      key: "fn",
      done: conflict === null,
      Icon: GlobeIcon,
      title: "Free up the fn key",
      body: `${conflict ?? ""} In Keyboard settings, set “Press 🌐 key to” to “Do Nothing”.`,
      action: (
        <button className="btn" onClick={() => call("open_keyboard_settings")}>
          Open Settings
        </button>
      ),
    });
  }
  const total = steps.length;
  const done = steps.filter((s) => s.done).length;
  const current = steps.findIndex((s) => !s.done);
  const lead = total - done === 1 ? "One last step" : `${COUNT_WORDS[total]} quick steps`;

  return (
    <section className="setup" aria-label="Setup">
      <div className="setup-head">
        <div>
          <h2>Finish setting up</h2>
          <p>
            {lead}, then hold {talkKey} in any app to talk.
          </p>
        </div>
        <span className="pill">
          {done} of {total} done
        </span>
      </div>
      <div className="setup-meter" aria-hidden>
        <span style={{ width: `${(done / total) * 100}%` }} />
      </div>
      <ol className="steps">
        {steps.map((s, i) => (
          <li key={s.key} className={`step${s.done ? " done" : ""}${i === current ? " current" : ""}`}>
            <span className="step-mark">{s.done ? <CheckIcon size={14} strokeWidth={2.5} /> : <s.Icon size={15} />}</span>
            <div className="step-text">
              <h3>{s.title}</h3>
              {!s.done && s.body && <p>{s.body}</p>}
              {s.extra && <div className="step-extra">{s.extra}</div>}
            </div>
            <div className="step-action">{s.done ? <span className="done-label">Done</span> : s.action}</div>
          </li>
        ))}
      </ol>
    </section>
  );
}

/** How many dictations to draw at first; more appear on request. */
const PAGE_SIZE = 150;

function Dictations({ history, talkKey, onRemove }: { history: Entry[]; talkKey: string; onRemove: (e: Entry) => void }) {
  const [query, setQuery] = useState("");
  const [limit, setLimit] = useState(PAGE_SIZE);
  const search = useRef<HTMLInputElement>(null);
  const openedAt = useRef(Date.now());

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey && e.key === "f") {
        e.preventDefault();
        search.current?.focus();
        search.current?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const q = query.trim().toLowerCase();
  const matches = useMemo(() => (q ? history.filter((e) => e.text.toLowerCase().includes(q)) : history), [history, q]);
  const groups = useMemo(() => {
    const out: { key: string; label: string; entries: Entry[] }[] = [];
    for (const entry of matches.slice(0, limit)) {
      const key = dayKey(entry.at_ms);
      if (out.length && out[out.length - 1].key === key) out[out.length - 1].entries.push(entry);
      else out.push({ key, label: dayLabel(entry.at_ms), entries: [entry] });
    }
    return out;
  }, [matches, limit]);

  return (
    <section className="dictations" aria-label="Dictations">
      <div className="list-head">
        <h2>Dictations</h2>
        {history.length > 0 && <span className="count">{history.length.toLocaleString()}</span>}
        <label className="search">
          <SearchIcon size={14} />
          <input
            ref={search}
            type="search"
            placeholder="Search"
            value={query}
            spellCheck={false}
            onChange={(e) => {
              setQuery(e.target.value);
              setLimit(PAGE_SIZE);
            }}
            onKeyDown={(e) => e.key === "Escape" && setQuery("")}
            aria-label="Search dictations"
          />
          {!query && <kbd className="search-hint">⌘F</kbd>}
        </label>
      </div>

      {history.length === 0 ? (
        <div className="empty">
          <div className="empty-art" aria-hidden>
            <KeyCap label={talkKey} />
          </div>
          <h3>No dictations yet</h3>
          <p>Hold {talkKey} in any app and start talking. Everything you say shows up here, and stays on this Mac.</p>
        </div>
      ) : matches.length === 0 ? (
        <div className="empty small">
          <h3>Nothing matches “{query.trim()}”</h3>
          <p>Try fewer or different words.</p>
        </div>
      ) : (
        <>
          {groups.map((g) => (
            <div className="day" key={g.key}>
              <h3 className="day-label">{g.label}</h3>
              <ul className="day-list">
                {g.entries.map((entry) => (
                  <Row
                    key={entry.at_ms}
                    entry={entry}
                    query={q}
                    fresh={entry.at_ms > openedAt.current}
                    onRemove={onRemove}
                  />
                ))}
              </ul>
            </div>
          ))}
          {matches.length > limit && (
            <button className="btn more" onClick={() => setLimit((n) => n + PAGE_SIZE)}>
              Show older dictations
            </button>
          )}
        </>
      )}
    </section>
  );
}

function Row({ entry, query, fresh, onRemove }: { entry: Entry; query: string; fresh: boolean; onRemove: (e: Entry) => void }) {
  const [copied, setCopied] = useState(false);
  const timer = useRef<number>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);

  const copy = async () => {
    await navigator.clipboard.writeText(entry.text);
    setCopied(true);
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setCopied(false), 1500);
  };

  return (
    <li className={`row${fresh ? " fresh" : ""}`}>
      <time
        dateTime={new Date(entry.at_ms).toISOString()}
        title={`${entry.audio_seconds.toFixed(1)} s spoken, written in ${(entry.took_ms / 1000).toFixed(1)} s`}
      >
        {timeLabel(entry.at_ms)}
      </time>
      <p className="row-text">{highlight(entry.text, query)}</p>
      <div className="row-actions">
        <button className={`icon-btn${copied ? " ok" : ""}`} aria-label={copied ? "Copied" : "Copy"} data-tip={copied ? "Copied" : "Copy"} onClick={copy}>
          {copied ? <CheckIcon size={15} strokeWidth={2.25} /> : <CopyIcon size={15} />}
        </button>
        <button className="icon-btn danger" aria-label="Delete" data-tip="Delete" onClick={() => onRemove(entry)}>
          <TrashIcon size={15} />
        </button>
      </div>
    </li>
  );
}

function highlight(text: string, q: string): ReactNode {
  if (!q) return text;
  const lower = text.toLowerCase();
  const parts: ReactNode[] = [];
  let i = 0;
  for (let j = lower.indexOf(q); j >= 0; j = lower.indexOf(q, i)) {
    if (j > i) parts.push(text.slice(i, j));
    parts.push(<mark key={j}>{text.slice(j, j + q.length)}</mark>);
    i = j + q.length;
  }
  parts.push(text.slice(i));
  return parts;
}

function StatsCard({ stats }: { stats: Stats }) {
  const pace = stats.wpm / TYPING_WPM;
  const streakCaption =
    stats.streak === 0
      ? "Talk today to start one"
      : !stats.talkedToday
        ? "Talk today to keep it going"
        : stats.bestStreak > stats.streak
          ? `Your best is ${stats.bestStreak} days`
          : "Your best yet";

  return (
    <section className="card stats">
      <Stat
        label="Words dictated"
        tag={<span className="stat-chip blue"><WaveIcon size={13} strokeWidth={2.2} /></span>}
        value={compact(stats.words)}
        caption={
          stats.words === 0
            ? "Your words will add up here"
            : stats.savedMinutes >= 1
              ? `About ${duration(stats.savedMinutes)} of typing saved`
              : `${stats.wordsToday.toLocaleString()} today`
        }
      />
      <Stat
        label="Speaking pace"
        tag={<span className="stat-chip violet"><GaugeIcon size={13} strokeWidth={2.2} /></span>}
        value={stats.wpm ? String(stats.wpm) : "–"}
        unit={stats.wpm ? "wpm" : undefined}
        caption={pace >= 1.2 ? `${pace.toFixed(1)}× faster than typing` : "Words per minute"}
      />
      <Stat
        label="Day streak"
        value={String(stats.streak)}
        unit={stats.streak === 1 ? "day" : "days"}
        caption={streakCaption}
        tag={
          <span className={`stat-chip ${stats.talkedToday && stats.streak > 0 ? "amber" : ""}`}>
            <StreakFlame lit={stats.talkedToday && stats.streak > 0} />
          </span>
        }
      />
    </section>
  );
}

/** The label on the left, an optional tag on the right, then the number. */
function Eyebrow({ label, tag }: { label: string; tag?: ReactNode }) {
  return (
    <div className="stat-label">
      <span>{label}</span>
      {tag}
    </div>
  );
}

function Stat(props: { label: string; value: string; unit?: string; caption: string; tag?: ReactNode }) {
  const { label, value, unit, caption, tag } = props;
  return (
    <div className="stat">
      <Eyebrow label={label} tag={tag} />
      <div className="stat-value">
        {value}
        {unit && <small>{unit}</small>}
      </div>
      <div className="stat-caption">{caption}</div>
    </div>
  );
}

const BAR_AREA = 64;

function WeekChart({ week, lastWeekWords }: { week: Stats["week"]; lastWeekWords: number }) {
  const [hover, setHover] = useState<number | null>(null);
  const max = Math.max(1, ...week.map((d) => d.words));
  const total = week.reduce((sum, d) => sum + d.words, 0);
  const activeDays = week.filter((d) => d.words > 0).length;
  const average = activeDays ? total / activeDays : 0;
  const longDay = (ms: number) => new Date(ms).toLocaleDateString([], { weekday: "long", month: "short", day: "numeric" });
  const change = lastWeekWords > 0 ? Math.round(((total - lastWeekWords) / lastWeekWords) * 100) : null;
  // The change is a badge beside the total; the line under it says what it's compared with.
  const badge =
    change === null || total === 0
      ? null
      : change === 0
        ? "Same"
        : change >= 100
          ? `↑ ${(total / lastWeekWords).toFixed(1)}×`
          : `${change > 0 ? "↑" : "↓"} ${Math.abs(change)}%`;
  const caption =
    total === 0
      ? "Nothing yet this week"
      : change === null
        ? `On ${activeDays} of 7 days`
        : `vs ${compact(lastWeekWords)} the week before`;
  const avgY = Math.round((average / max) * BAR_AREA);

  return (
    <section className="card week">
      <div className="week-head">
        <Eyebrow
          label="Last 7 days"
          tag={badge && <span className={`trend${change! > 0 ? " up" : ""}`}>{badge}</span>}
        />
        <div className="stat-value">
          {compact(total)}
          <small>words</small>
        </div>
        <div className="stat-caption">{caption}</div>
      </div>
      <div className="week-plot" onMouseLeave={() => setHover(null)}>
        {activeDays > 1 && (
          <div className="week-avg" style={{ bottom: avgY }} aria-hidden>
            <span>avg</span>
          </div>
        )}
        {week.map((d, i) => {
          const h = d.words ? Math.max(4, Math.round((d.words / max) * BAR_AREA)) : 0;
          return (
            <div
              key={d.day}
              className={`week-col${i === 6 ? " today" : ""}${hover === i ? " hover" : ""}${d.words ? "" : " zero"}`}
              onMouseEnter={() => setHover(i)}
              aria-hidden
            >
              <div className="week-slot">
                <div className="week-bar" style={{ height: h || 2 }} />
              </div>
              <span className="week-day">{new Date(d.day).toLocaleDateString([], { weekday: "narrow" })}</span>
              {hover === i && (
                <div className="week-tip">
                  <strong>{d.words ? `${d.words.toLocaleString()} words` : "No dictation"}</strong>
                  <span>{i === 6 ? "Today" : longDay(d.day)}</span>
                </div>
              )}
            </div>
          );
        })}
      </div>
      <table className="sr-only">
        <caption>Words dictated per day, last 7 days</caption>
        <tbody>
          {week.map((d) => (
            <tr key={d.day}>
              <th scope="row">{longDay(d.day)}</th>
              <td>{d.words}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
