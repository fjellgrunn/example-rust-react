import { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import {
  Check,
  ChevronRight,
  Database,
  RefreshCw,
  ShieldCheck,
  Wifi,
  WifiOff,
} from "lucide-react";
import { Mark } from "../Scenery";
import {
  Fault,
  read,
  registrationPath,
  submit,
  type Protocol,
  type View,
} from "./client";
import "@fontsource-variable/dm-sans";
import "@fontsource/ibm-plex-mono/latin-500.css";
import "./style.css";

function Pitch() {
  return (
    <svg viewBox="0 0 400 250" className="pitch" aria-hidden="true">
      <defs>
        <pattern
          id="stripes"
          width="70"
          height="250"
          patternUnits="userSpaceOnUse"
        >
          <rect width="35" height="250" fill="#a2d4a9" opacity=".15" />
        </pattern>
      </defs>
      <rect width="400" height="250" fill="url(#stripes)" />
      <g fill="none" stroke="#cbe2c5" strokeWidth="2">
        <path d="M8 8h384v234H8zM200 8v234M8 54h63v142H8M392 54h-63v142h63M8 89h24v72H8M392 89h-24v72h24" />
        <circle cx="200" cy="125" r="37" />
        <path d="M71 96a38 38 0 0 1 0 58M329 96a38 38 0 0 0 0 58M8 22a14 14 0 0 0 14-14m356 0a14 14 0 0 0 14 14M8 228a14 14 0 0 1 14 14m356 0a14 14 0 0 1 14-14" />
      </g>
      <g fill="#cbe2c5">
        <circle cx="200" cy="125" r="3" />
        <circle cx="47" cy="125" r="3" />
        <circle cx="353" cy="125" r="3" />
      </g>
    </svg>
  );
}

function Roster() {
  const [view, setView] = useState<View>();
  const [protocol, setProtocol] = useState<Protocol>("REST");
  const [busy, setBusy] = useState(true);
  const [offline, setOffline] = useState(false);
  const [submitted, setSubmitted] = useState(false);
  const [status, setStatus] = useState("Reading the roster…");
  const floor = useRef(0);
  const review = useRef<View | undefined>(undefined);

  function failed(reason: unknown, sending: boolean) {
    const prior = view ?? review.current;
    setView(undefined);
    setSubmitted(false);
    if (reason instanceof Fault && reason.code === "DENIED") {
      if (prior) floor.current = prior.revision + 1;
      review.current = undefined;
      setStatus("Access unavailable. The local lineup was cleared.");
    } else if (reason instanceof Fault && reason.code === "CONFLICT") {
      // A conditional write can lose a race without changing eligibility.
      // Keep its evidence for comparison but block resubmission until a fresh read.
      if (sending) {
        review.current = prior;
        setStatus(
          "Submission conflict. Refresh and review the lineup before submitting.",
        );
      } else {
        if (prior) floor.current = prior.revision + 1;
        review.current = undefined;
        setStatus("Conflicting roster evidence. A newer revision is required.");
      }
    } else {
      // A transport failure says nothing about the last observed evidence.
      review.current = prior;
      setStatus(
        sending
          ? "Submission outcome unknown. Refresh before deciding whether to retry."
          : "Could not confirm the roster. Check the local service and refresh.",
      );
    }
  }
  async function refresh(via: Protocol) {
    setBusy(true);
    setSubmitted(false);
    setProtocol(via);
    setOffline(false);
    setStatus("Checking the authority…");
    try {
      const next = await read(via, floor.current, view ?? review.current);
      floor.current = next.revision;
      review.current = undefined;
      setView(next);
      const changed =
        view &&
        view.count === next.count &&
        view.players.some((p, i) => p.player.pk !== next.players[i]?.player.pk);
      setStatus(
        changed
          ? "Same count, different lineup. Review the players before submitting."
          : "The authority will recheck every player when you submit.",
      );
    } catch (e) {
      failed(e, false);
    } finally {
      setBusy(false);
    }
  }
  useEffect(() => {
    void refresh("REST");
  }, []);
  async function send() {
    if (!view || busy || offline || submitted) return;
    setBusy(true);
    setStatus("Rechecking eligibility…");
    try {
      await submit(protocol, view);
      setSubmitted(true);
      setStatus(`Lineup accepted at revision ${view.revision}.`);
    } catch (e) {
      failed(e, true);
    } finally {
      setBusy(false);
    }
  }
  function disconnect() {
    setOffline(true);
    setStatus(
      "Last observed lineup. Reconnect to check eligibility before submitting.",
    );
  }

  return (
    <>
      <header>
        <div className="wrap">
          <div className="brand">
            <Mark />
            <strong>Fjell</strong>
            <span>/</span> Roster
          </div>
          <span className="tag">
            <Database size={16} aria-hidden />
            Local PostgreSQL
          </span>
        </div>
      </header>
      <main className="wrap">
        <div className="title">
          <div>
            <p className="eyebrow">North League · 2026 season</p>
            <h1>Harbor FC</h1>
          </div>
          <span className={offline ? "signal offline" : "signal"}>
            {offline ? (
              <WifiOff size={17} aria-hidden />
            ) : (
              <Wifi size={17} aria-hidden />
            )}
            {offline
              ? "Offline"
              : busy
                ? "Checking"
                : view
                  ? "Connected"
                  : "Unconfirmed"}
          </span>
        </div>
        <div className="columns">
          <section aria-label="Roster" className="sheet">
            <div className="score">
              <Pitch />
              <div>
                <p>{offline ? "Last observed" : "Eligible players"}</p>
                <strong data-testid="count">{view?.count ?? "—"}</strong>
                <p className="revision">
                  {view ? `Revision ${view.revision}` : "Awaiting authority"}
                </p>
              </div>
            </div>
            <h2>Team sheet</h2>
            {view && view.count > 0 ? (
              <ul>
                {view.players.map((p) => (
                  <li key={p.player.pk}>
                    <span className="avatar" aria-hidden>
                      {p.name
                        .split(" ")
                        .map((n) => n[0])
                        .slice(0, 2)
                        .join("")}
                    </span>
                    <div>
                      <strong>{p.name}</strong>
                      <small>Player “{p.player.pk}”</small>
                    </div>
                    <span className="reg">Reg. {p.registration.pk}</span>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="empty">
                {view ? "No eligible players." : "No confirmed lineup."}
              </p>
            )}
          </section>
          <section className="controls" aria-label="Coach controls">
            <h2>Coach controls</h2>
            <div className="switch" role="group" aria-label="Choose an API">
              {(["REST", "GraphQL"] as const).map((via) => (
                <button
                  key={via}
                  disabled={busy || offline}
                  aria-pressed={protocol === via}
                  onClick={() => void refresh(via)}
                >
                  {via}
                </button>
              ))}
            </div>
            <div className="connections">
              <button
                disabled={busy || (!offline && !view)}
                onClick={offline ? () => void refresh(protocol) : disconnect}
              >
                {offline ? (
                  <Wifi size={17} aria-hidden />
                ) : (
                  <WifiOff size={17} aria-hidden />
                )}
                {offline ? "Reconnect" : "Go offline"}
              </button>
              <button
                disabled={busy || offline}
                onClick={() => void refresh(protocol)}
              >
                <RefreshCw size={16} aria-hidden />
                Refresh
              </button>
            </div>
            <div className="submission">
              <p role="status">{status}</p>
              <button
                className="submit"
                onClick={() => void send()}
                disabled={busy || offline || !view?.count || submitted}
              >
                {submitted ? (
                  <Check size={19} aria-hidden />
                ) : (
                  <ShieldCheck size={19} aria-hidden />
                )}
                {submitted ? "Submitted" : "Submit lineup"}
              </button>
            </div>
          </section>
        </div>
        <details>
          <summary>
            <ChevronRight size={18} aria-hidden />
            Try a change while offline
          </summary>
          <p>
            Choose <strong>Go offline</strong>. In a second terminal, use the
            same local demo database and run the correction from the repository
            root.
          </p>
          {view ? (
            <code>cargo run --locked -- --roster-correct {view.revision}</code>
          ) : (
            <p>Refresh to get the current revision first.</p>
          )}
          <p>
            Choose <strong>Reconnect</strong>. The count stays at two. One
            player changes. Each registration keeps its complete key, nearest
            parent first ({registrationPath}).
          </p>
        </details>
        <footer>
          Synthetic players · Only the host can change eligibility.
        </footer>
      </main>
    </>
  );
}

createRoot(document.getElementById("root")!).render(<Roster />);
