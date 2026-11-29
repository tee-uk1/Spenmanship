import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type FixResult, type HistoryItem, type HistoryKeep, type Suggestion } from "../api";
import { Button, Section, Select, TextInput } from "./ui";

const KEEP_OPTIONS: { value: HistoryKeep; label: string }[] = [
  { value: "forever", label: "Forever" },
  { value: "days30", label: "30 days" },
  { value: "days7", label: "7 days" },
  { value: "off", label: "Don't keep history" },
];

function when(seconds: number) {
  return new Date(seconds * 1000).toLocaleString(undefined, {
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function Suggestions({ result, onDone }: { result: FixResult; onDone: () => void }) {
  const [left, setLeft] = useState<Suggestion[]>(result.suggestions);
  const [error, setError] = useState("");
  if (result.added.length > 0) {
    return (
      <p className="mt-2 text-sm text-emerald-700 dark:text-emerald-300" role="status">
        Added to your dictionary: {result.added.map((s) => s.phrase).join(", ")}.
      </p>
    );
  }
  if (left.length === 0) return null;
  const drop = (s: Suggestion) => {
    const rest = left.filter((x) => x !== s);
    setLeft(rest);
    if (rest.length === 0) onDone();
  };
  return (
    <div className="mt-3 rounded-lg bg-amber-50 p-3 text-sm dark:bg-amber-500/10" role="status">
      <p className="font-medium">Add to your dictionary, so it's right next time?</p>
      <ul className="mt-2 space-y-1">
        {left.map((s) => (
          <li key={s.phrase} className="flex flex-wrap items-center justify-between gap-2">
            <span>
              <strong>{s.phrase}</strong>
              {s.sounds_like && <span className="text-black/60 dark:text-white/60"> (heard as "{s.sounds_like}")</span>}
            </span>
            <span className="flex gap-1">
              <Button
                kind="primary"
                label={`Add ${s.phrase} to the dictionary`}
                onClick={() => api.learnWord(s.phrase, s.sounds_like).then(() => drop(s), (e) => setError(String(e)))}
              >
                Add
              </Button>
              <Button label={`Don't add ${s.phrase}`} onClick={() => drop(s)}>
                No thanks
              </Button>
            </span>
          </li>
        ))}
      </ul>
      {error && <p className="mt-2 text-red-700 dark:text-red-300">{error}</p>}
    </div>
  );
}

export function History({
  keep,
  onKeepChange,
  fixRequest,
}: {
  keep: HistoryKeep;
  onKeepChange: (k: HistoryKeep) => void;
  /** Changes when the user asks to fix their last dictation (tray menu). */
  fixRequest: number;
}) {
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<HistoryItem[]>([]);
  const [editing, setEditing] = useState<{ id: number; text: string } | null>(null);
  const [fixed, setFixed] = useState<{ id: number; result: FixResult } | null>(null);
  const [copied, setCopied] = useState<number | null>(null);
  const [confirmClear, setConfirmClear] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    const load = () => api.searchHistory(query).then(setItems, (e) => setError(String(e)));
    const t = setTimeout(load, 150);
    const sub = listen("dictation-result", () => setTimeout(load, 300));
    return () => {
      clearTimeout(t);
      sub.then((f) => f());
    };
  }, [query]);

  // "Fix last dictation" from the tray: open the newest one for editing.
  useEffect(() => {
    if (!fixRequest) return;
    setQuery("");
    api.searchHistory("").then((all) => {
      setItems(all);
      if (all[0]) setEditing({ id: all[0].id, text: all[0].text });
    });
  }, [fixRequest]);

  const saveFix = async () => {
    if (!editing) return;
    try {
      const result = await api.fixDictation(editing.id, editing.text);
      setItems((all) => all.map((i) => (i.id === editing.id ? { ...i, text: editing.text.trimEnd() } : i)));
      setFixed({ id: editing.id, result });
      setEditing(null);
    } catch (e) {
      setError(String(e));
    }
  };

  const copy = async (item: HistoryItem) => {
    await navigator.clipboard.writeText(item.text);
    setCopied(item.id);
    setTimeout(() => setCopied((c) => (c === item.id ? null : c)), 1500);
  };

  return (
    <Section title="History" hint="Your past dictations. They're stored only on this PC.">
      <div className="grid gap-3 sm:grid-cols-[1fr_auto] sm:items-end">
        <TextInput label="Search" value={query} onChange={setQuery} placeholder="Search words, or an app like outlook" />
        <Select label="Keep" value={keep} options={KEEP_OPTIONS} onChange={onKeepChange} />
      </div>
      {error && <p className="mt-2 text-sm text-red-700 dark:text-red-300">{error}</p>}

      {keep === "off" && (
        <p className="mt-4 text-sm text-black/60 dark:text-white/60">History is off. New dictations aren't saved.</p>
      )}

      {items.length === 0 ? (
        <p className="mt-5 text-sm text-black/60 dark:text-white/60">
          {query ? "Nothing matches that search." : "No dictations saved yet."}
        </p>
      ) : (
        <ul className="mt-5 space-y-3" aria-label="Past dictations">
          {items.map((item) => (
            <li key={item.id} className="rounded-xl border border-black/10 p-3 dark:border-white/10">
              <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-black/50 dark:text-white/50">
                <span>
                  {when(item.created_at)}
                  {item.app ? ` · ${item.app}` : ""}
                  {item.ai ? " · tidied by AI" : ""}
                </span>
                <span className="flex gap-1">
                  <Button label="Fix this dictation" onClick={() => setEditing({ id: item.id, text: item.text })}>
                    Fix
                  </Button>
                  <Button label="Copy this dictation" onClick={() => copy(item)}>
                    {copied === item.id ? "Copied" : "Copy"}
                  </Button>
                  <Button
                    kind="danger"
                    label="Delete this dictation"
                    onClick={() =>
                      api.deleteHistory(item.id).then(
                        () => setItems((all) => all.filter((i) => i.id !== item.id)),
                        (e) => setError(String(e)),
                      )
                    }
                  >
                    Delete
                  </Button>
                </span>
              </div>
              {editing?.id === item.id ? (
                <form
                  className="mt-2"
                  onSubmit={(e) => {
                    e.preventDefault();
                    saveFix();
                  }}
                >
                  <label className="sr-only" htmlFor={`fix-${item.id}`}>
                    Corrected text
                  </label>
                  <textarea
                    id={`fix-${item.id}`}
                    autoFocus
                    rows={Math.min(8, Math.max(2, item.text.split("\n").length + 1))}
                    value={editing.text}
                    onChange={(e) => setEditing({ id: item.id, text: e.target.value })}
                    className="w-full rounded-lg border border-black/10 bg-white px-3 py-2 text-sm dark:border-white/15 dark:bg-[#16211f]"
                  />
                  <p className="mt-1 text-xs text-black/50 dark:text-white/50">
                    Correct any words Spenmanship got wrong. It learns names and terms from your fixes.
                  </p>
                  <div className="mt-2 flex gap-1">
                    <Button kind="primary" type="submit">
                      Save fix
                    </Button>
                    <Button onClick={() => setEditing(null)}>Cancel</Button>
                  </div>
                </form>
              ) : (
                <p className="mt-2 whitespace-pre-wrap text-sm">{item.text}</p>
              )}
              {fixed?.id === item.id && <Suggestions result={fixed.result} onDone={() => setFixed(null)} />}
              {item.raw.trim() !== item.text.trim() && (
                <details className="mt-2 text-xs text-black/50 dark:text-white/50">
                  <summary className="cursor-pointer">What was heard</summary>
                  <p className="mt-1 whitespace-pre-wrap">{item.raw}</p>
                </details>
              )}
            </li>
          ))}
        </ul>
      )}

      {items.length > 0 && !query && (
        <div className="mt-5 flex items-center gap-2">
          {confirmClear ? (
            <>
              <span className="text-sm">Delete every saved dictation? This can't be undone.</span>
              <Button
                kind="danger"
                onClick={() =>
                  api.clearHistory().then(
                    () => {
                      setItems([]);
                      setConfirmClear(false);
                    },
                    (e) => setError(String(e)),
                  )
                }
              >
                Delete all
              </Button>
              <Button onClick={() => setConfirmClear(false)}>Cancel</Button>
            </>
          ) : (
            <Button kind="danger" onClick={() => setConfirmClear(true)}>
              Delete all history
            </Button>
          )}
        </div>
      )}
    </Section>
  );
}
