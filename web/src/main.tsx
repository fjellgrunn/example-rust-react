import { StrictMode, useState, useEffect, useRef, type FormEvent } from "react";
import { createRoot } from "react-dom/client";
import { useProviderOperation } from "@fjell/providers";
import {
  ArrowUpRight,
  ArrowUpDown,
  BookOpen,
  CalendarDays,
  Check,
  ChevronDown,
  ChevronRight,
  CodeXml,
  Coffee,
  Database,
  FileJson,
  FileText,
  Fingerprint,
  GitBranch,
  Landmark,
  Link2,
  Moon,
  RefreshCw,
  Ship,
  Store,
  TramFront,
  Utensils,
  type LucideIcon,
} from "lucide-react";
import {
  guided,
  read,
  save,
  LedgerError,
  type Protocol,
  type Reply,
} from "./api";
import {
  account,
  categories,
  dateLabel,
  isCategory,
  money,
  month,
  type Entry,
  type Category,
  type Statement,
} from "./model";
import { Scenery, Mark } from "./Scenery";
import "@fontsource-variable/dm-sans";
import "@fontsource/ibm-plex-mono/latin-500.css";
import "./style.css";

type Tab = "Details" | "Request" | "Response";
const tabs: [Tab, LucideIcon][] = [
  ["Details", Fingerprint],
  ["Request", CodeXml],
  ["Response", FileJson],
];
const merchantIcons: Record<string, LucideIcon> = {
  "m-9": BookOpen,
  "m-10": Ship,
  "m-11": Utensils,
  "m-12": TramFront,
  "m-13": Moon,
  "m-14": Coffee,
};

function name(entry: Entry) {
  return entry.merchant?.name ?? "Merchant unavailable";
}
function label(text: string) {
  return text[0]?.toUpperCase() + text.slice(1);
}
function Icon({ entry }: { entry: Entry }) {
  const id = String(entry.merchant?.key.pk ?? "unknown");
  const Image = merchantIcons[id] ?? Store;
  return (
    <span className={`merchant-icon merchant-${id}`}>
      <Image aria-hidden size={19} />
    </span>
  );
}

function Header() {
  return (
    <header className="top">
      <div className="frame">
        <div className="wordmark">
          <Mark />
          <strong>Fjell</strong>
          <span className="slash">/</span>
          <span>Ledger</span>
        </div>
        <div className="tools">
          <span className="status">
            <span />
            {guided ? "Browser demo" : "Local PostgreSQL"}
          </span>
          <a href="https://github.com/fjellgrunn/example-rust-react">
            <GitBranch size={16} aria-hidden />
            Source
            <ArrowUpRight size={14} aria-hidden />
          </a>
        </div>
      </div>
    </header>
  );
}

function Summary({ statement }: { statement: Statement }) {
  const spent = statement.entries.reduce(
    (n, row) => n + Math.max(-row.amountMinor, 0),
    0,
  );
  const merchants = new Set(
    statement.entries.flatMap((row) =>
      row.merchant ? [row.merchant.key.pk] : [],
    ),
  );
  return (
    <section className="summary" aria-label="Statement summary">
      <Scenery />
      <div className="figures">
        <div className="kicker">Spent this month</div>
        <strong>{money(spent)}</strong>
        <div className="stats">
          {statement.entries.length} entries <span aria-hidden>·</span>{" "}
          {merchants.size} merchants
        </div>
      </div>
    </section>
  );
}

interface ActivityProps {
  items: Entry[];
  selected: number;
  select: (n: number) => void;
  disabled: boolean;
}
function Activity({ items, selected, select, disabled }: ActivityProps) {
  const [reverse, setReverse] = useState(false);
  const [filter, setFilter] = useState("all");
  const sorted = items
    .filter((r) => filter === "all" || r.category === filter)
    .sort(
      (a, b) =>
        (a.postedOn.localeCompare(b.postedOn) || a.key.pk - b.key.pk) *
        (reverse ? -1 : 1),
    );
  return (
    <section className="activity" aria-labelledby="activity-title">
      <div className="bar">
        <h2 id="activity-title">Activity</h2>
        <div className="filters">
          <div className="select-wrap small">
            <select
              aria-label="Filter by category"
              value={filter}
              onChange={(e) => setFilter(e.currentTarget.value)}
            >
              <option value="all">All categories</option>
              {categories.map((c) => (
                <option key={c} value={c}>
                  {label(c)}
                </option>
              ))}
            </select>
            <ChevronDown size={15} aria-hidden />
          </div>
          <button
            className="square"
            aria-label={reverse ? "Sort oldest first" : "Sort newest first"}
            title={reverse ? "Newest first" : "Oldest first"}
            onClick={() => setReverse(!reverse)}
          >
            <ArrowUpDown size={16} aria-hidden />
          </button>
        </div>
      </div>
      {sorted.length === 0 ? (
        <div className="empty">
          No matching entries.{" "}
          {filter !== "all" && (
            <button
              type="button"
              className="plain"
              onClick={() => setFilter("all")}
            >
              Clear filter
            </button>
          )}
        </div>
      ) : (
        <ul>
          {sorted.map((entry) => (
            <li key={entry.key.pk}>
              <button
                type="button"
                className="line"
                aria-pressed={entry.key.pk === selected}
                disabled={disabled}
                onClick={() => select(entry.key.pk)}
              >
                <Icon entry={entry} />
                <span className="who">
                  <b>{name(entry)}</b>
                  <time dateTime={entry.postedOn}>
                    {dateLabel(entry.postedOn)} <span>·</span> Entry{" "}
                    {entry.key.pk}
                  </time>
                </span>
                <span className="category">{label(entry.category)}</span>
                <span className="amount">{money(entry.amountMinor)}</span>
                <ChevronRight size={17} aria-hidden />
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function Path({ entry }: { entry: Entry }) {
  return (
    <div className="identity">
      <div className="eyeline">
        <h3>Item path</h3>
        <span className="note">Root first</span>
      </div>
      <ol>
        <li>
          <Landmark size={15} aria-hidden />
          <span>Account</span>
          <code>{account}</code>
        </li>
        <li>
          <FileText size={15} aria-hidden />
          <span>Statement</span>
          <code>{month}</code>
        </li>
        <li>
          <Fingerprint size={15} aria-hidden />
          <span>Entry</span>
          <code>{entry.key.pk}</code>
        </li>
      </ol>
      {entry.merchant && (
        <div className="reference">
          <Link2 size={15} aria-hidden />
          <span>Merchant reference</span>
          <code>{entry.merchant.key.pk}</code>
        </div>
      )}
    </div>
  );
}

function RequestView({
  last,
  tab,
  protocol,
}: {
  last: Reply<Statement | Entry>;
  tab: Tab;
  protocol: Protocol;
}) {
  const { request, response } = last;
  const details = request.body;
  const requestBody =
    protocol === "GraphQL" && details
      ? String(details.query) +
        "\n\nVariables\n" +
        JSON.stringify(details.variables, null, 2)
      : details
        ? JSON.stringify(details, null, 2)
        : null;
  return (
    <div className="code-area">
      <div className="eyeline">
        <h3>
          {guided ? "Example" : "Last"} {tab.toLowerCase()}
        </h3>
        <span className="note">{protocol}</span>
      </div>
      <p className="route">
        <b>{request.method}</b> <code>{request.path}</code>
      </p>
      {tab === "Request" ? (
        <>
          <p className="info">
            {guided
              ? "The local React app sends this request to Rust. This preview uses sample data in memory."
              : "The local app sends this request to the Rust service."}
          </p>
          <pre role="region" tabIndex={0} aria-label="Request details">
            X-Fjell-Demo: ledger
            {requestBody
              ? "\nContent-Type: application/json\n\n" + requestBody
              : ""}
          </pre>
        </>
      ) : (
        <pre role="region" tabIndex={0} aria-label="Response JSON">
          {JSON.stringify(response, null, 2)}
        </pre>
      )}
    </div>
  );
}

async function change(protocol: Protocol, row: Entry, category: Category) {
  try {
    return { ok: true as const, result: await save(protocol, row, category) };
  } catch (error) {
    return {
      ok: false as const,
      stale: error instanceof LedgerError && error.code === "CONFLICT",
    };
  }
}

function App() {
  const [protocol, setProtocol] = useState<Protocol>("REST");
  const [tab, setTab] = useState<Tab>("Details");
  const [version, refresh] = useState(0);
  const [selected, setSelected] = useState(0);
  const [statement, setStatement] = useState<Statement>();
  const [last, setLast] = useState<Reply<Entry | Statement>>();
  const [draft, setDraft] = useState<Category>();
  const [problem, setProblem] = useState("");
  const [notice, setNotice] = useState("");
  const [loading, setLoading] = useState(true);
  const panel = useRef<HTMLElement>(null);
  const saving = useRef(false);
  const { execute, loading: writing } = useProviderOperation(change);
  const busy = writing || loading;
  const entry =
    statement?.entries.find((i) => i.key.pk === selected) ??
    statement?.entries[0];

  useEffect(() => {
    const scope = new AbortController();
    setLoading(true);
    setProblem("");
    setNotice("");
    setStatement(undefined);
    setLast(undefined);
    setDraft(undefined);
    read(protocol, scope.signal)
      .then((result) => {
        if (scope.signal.aborted) return;
        setStatement(result.value);
        setLast(result);
        setSelected((previous) =>
          result.value.entries.some((item) => item.key.pk === previous)
            ? previous
            : (result.value.entries[0]?.key.pk ?? 0),
        );
      })
      .catch(() => {
        if (!scope.signal.aborted)
          setProblem(
            "The statement could not be loaded. Check the connection and try again.",
          );
      })
      .finally(() => {
        if (!scope.signal.aborted) setLoading(false);
      });
    return () => scope.abort();
  }, [protocol, version]);

  function select(n: number) {
    setSelected(n);
    setTab("Details");
    setDraft(undefined);
    setNotice("");
    if (matchMedia("(max-width: 850px)").matches) {
      panel.current?.focus({ preventScroll: true });
      panel.current?.scrollIntoView({ block: "start" });
    }
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (
      !entry ||
      statement?.status !== "open" ||
      !draft ||
      draft === entry.category ||
      busy ||
      saving.current ||
      problem
    )
      return;
    saving.current = true;
    setNotice("");
    try {
      const reply = await execute(protocol, entry, draft);
      if (!reply?.ok) {
        setProblem(
          reply?.stale
            ? "Another edit was saved first. Reload to see the current category."
            : "The edit could not be confirmed. Reload before trying again.",
        );
        return;
      }
      const saved = reply.result;
      setLast(saved);
      setStatement((prev) =>
        prev
          ? {
              ...prev,
              entries: prev.entries.map((e) =>
                e.key.pk === entry.key.pk ? saved.value : e,
              ),
            }
          : undefined,
      );
      setDraft(undefined);
      setNotice(
        guided
          ? "Updated in this tab. Switch APIs to compare."
          : `Saved via ${protocol}. Revision ${saved.value.revision}.`,
      );
    } finally {
      saving.current = false;
    }
  }

  return (
    <>
      <Header />
      <main className="frame">
        {guided && (
          <div className="guide-note">
            <span>
              Try both API views with sample data. Edits reset on reload.
            </span>
            <a href="../rust-react.html">
              Run with Rust <ArrowUpRight size={15} aria-hidden />
            </a>
          </div>
        )}
        <section className="title-block" aria-labelledby="account-title">
          <div>
            <div className="period">
              <CalendarDays size={15} aria-hidden />
              November 2026
            </div>
            <h1 id="account-title">
              {statement
                ? statement.account.label + " account"
                : "Account statement"}
            </h1>
          </div>
          <div className="transport">
            <div className="toggle" role="group" aria-label="API">
              {(["REST", "GraphQL"] as const).map((mode) => (
                <button
                  type="button"
                  key={mode}
                  aria-pressed={mode === protocol}
                  disabled={writing}
                  onClick={() => setProtocol(mode)}
                >
                  {mode === "REST" ? (
                    <CodeXml size={17} aria-hidden />
                  ) : (
                    <GitBranch size={16} aria-hidden />
                  )}
                  {mode}
                </button>
              ))}
            </div>
            <button
              type="button"
              disabled={busy}
              onClick={() => refresh((n) => n + 1)}
              className="square refresh"
              aria-label="Reload statement"
              title="Reload statement"
            >
              <RefreshCw size={17} aria-hidden />
            </button>
          </div>
        </section>
        {problem && (
          <div className="alert" role="alert">
            <span>{problem}</span>
            <button
              className="plain"
              disabled={busy}
              onClick={() => refresh((n) => n + 1)}
            >
              Reload
            </button>
          </div>
        )}
        {loading && (
          <div className="empty" role="status">
            Loading the statement…
          </div>
        )}
        {statement && last && (
          <div className="layout">
            <div className="left">
              <Summary statement={statement} />
              <Activity
                items={statement.entries}
                selected={selected}
                select={select}
                disabled={writing}
              />
            </div>
            <aside
              ref={panel}
              tabIndex={-1}
              className="inspection"
              aria-label="Entry inspector"
            >
              <div
                className="tabs"
                role="group"
                aria-label="Inspect the transaction"
              >
                {tabs.map(([name, Image]) => (
                  <button
                    key={name}
                    type="button"
                    aria-pressed={tab === name}
                    onClick={() => setTab(name)}
                  >
                    <Image size={16} aria-hidden />
                    {name}
                  </button>
                ))}
              </div>
              {tab !== "Details" ? (
                <RequestView last={last} tab={tab} protocol={protocol} />
              ) : entry ? (
                <div className="details">
                  <div className="detail-meta">
                    <span className="kicker">Entry {entry.key.pk}</span>
                    <span className="revision">Revision {entry.revision}</span>
                  </div>
                  <h2>{name(entry)}</h2>
                  <div className="big-amount">
                    {money(entry.amountMinor)} <small>{entry.currency}</small>
                  </div>
                  <form onSubmit={submit}>
                    {statement.status === "closed" && (
                      <p className="info">
                        This statement is closed. Categories are read-only.
                      </p>
                    )}
                    <label htmlFor="category">Category</label>
                    <div className="editor">
                      <div className="select-wrap">
                        <select
                          id="category"
                          disabled={
                            writing || !!problem || statement.status !== "open"
                          }
                          value={draft ?? entry.category}
                          onChange={(event) => {
                            const value = event.currentTarget.value;
                            if (isCategory(value)) setDraft(value);
                            setNotice("");
                          }}
                        >
                          {categories.map((c) => (
                            <option key={c} value={c}>
                              {label(c)}
                            </option>
                          ))}
                        </select>
                        <ChevronDown size={17} aria-hidden />
                      </div>
                      <button
                        type="submit"
                        className="save"
                        disabled={
                          busy ||
                          !!problem ||
                          !draft ||
                          draft === entry.category ||
                          statement.status !== "open"
                        }
                      >
                        {writing ? "Saving…" : "Save"}
                      </button>
                    </div>
                    {notice && (
                      <div role="status" className="notice">
                        <Check size={16} aria-hidden />
                        {notice}
                      </div>
                    )}
                    {problem && (
                      <button
                        type="button"
                        className="plain retry"
                        onClick={() => refresh((n) => n + 1)}
                      >
                        Reload before editing
                      </button>
                    )}
                  </form>
                  <Path entry={entry} />
                </div>
              ) : (
                <p className="empty">This statement has no entries.</p>
              )}
              <div className="base">
                <Database size={16} aria-hidden />
                {guided ? "In-memory example" : "Fjell Rust · PostgreSQL"}
                <span aria-hidden>/</span>
                {protocol}
              </div>
            </aside>
          </div>
        )}
      </main>
      <footer className="frame">
        <span>Synthetic account data</span>
        <a
          href={
            guided
              ? "../rust-react.html"
              : "https://getfjell.com/rust-react.html"
          }
        >
          How this works
          <ArrowUpRight size={15} aria-hidden />
        </a>
      </footer>
    </>
  );
}

const node = document.getElementById("root");
if (node)
  createRoot(node).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
