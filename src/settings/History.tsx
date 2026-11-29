import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type HistoryItem, type HistoryKeep } from "../api";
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

export function History({ keep, onKeepChange }: { keep: HistoryKeep; onKeepChange: (k: HistoryKeep) => void }) {
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<HistoryItem[]>([]);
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
              <p className="mt-2 whitespace-pre-wrap text-sm">{item.text}</p>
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
