import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  api,
  formatBytes,
  type DictationResult,
  type DownloadProgress,
  type EngineStatus,
  type Overview,
  type Settings,
  type StartupState,
} from "../api";
import { Dictionary } from "./Dictionary";
import { History } from "./History";
import { HotkeyField } from "./HotkeyField";
import { Models } from "./Models";
import { Snippets } from "./Snippets";
import { Styles } from "./Styles";
import { Section, Select, Tabs, Toggle } from "./ui";

type Tab = "settings" | "styles" | "dictionary" | "snippets" | "history";
const TABS: { value: Tab; label: string }[] = [
  { value: "settings", label: "Settings" },
  { value: "styles", label: "Styles" },
  { value: "dictionary", label: "Dictionary" },
  { value: "snippets", label: "Snippets" },
  { value: "history", label: "History" },
];

function AiStatus({ status, on }: { status: EngineStatus; on: boolean }) {
  if (!on) return null;
  const text = {
    ready: "Ready",
    loading: "Loading…",
    no_model: "No AI model yet: download one below",
    off: "Off",
    error: "Problem loading the AI model",
  }[status.state];
  const detail = "detail" in status ? status.detail : "";
  const cls =
    status.state === "ready"
      ? "text-emerald-700 dark:text-emerald-300"
      : status.state === "error" || status.state === "no_model"
        ? "text-amber-700 dark:text-amber-300"
        : "text-black/60 dark:text-white/60";
  return (
    <p className={`text-sm ${cls}`} aria-live="polite" title={detail}>
      AI model: {text}
      {status.state === "ready" ? ` · ${detail}` : ""}
      {status.state === "error" ? ` (${detail})` : ""}
    </p>
  );
}

const LANGUAGES = [
  { value: "en", label: "English" },
  { value: "auto", label: "Detect automatically" },
  { value: "es", label: "Spanish" },
  { value: "fr", label: "French" },
  { value: "de", label: "German" },
  { value: "it", label: "Italian" },
  { value: "pt", label: "Portuguese" },
  { value: "nl", label: "Dutch" },
  { value: "pl", label: "Polish" },
  { value: "hi", label: "Hindi" },
  { value: "ja", label: "Japanese" },
  { value: "zh", label: "Chinese" },
];

function StatusChip({ engine }: { engine: EngineStatus }) {
  const map = {
    ready: ["bg-emerald-100 text-emerald-900 dark:bg-emerald-500/20 dark:text-emerald-200", "Ready"],
    loading: ["bg-amber-100 text-amber-900 dark:bg-amber-500/20 dark:text-amber-200", "Loading model…"],
    no_model: ["bg-black/5 text-black/70 dark:bg-white/10 dark:text-white/70", "No speech model yet"],
    off: ["bg-black/5 text-black/70 dark:bg-white/10 dark:text-white/70", "Off"],
    error: ["bg-red-100 text-red-900 dark:bg-red-500/20 dark:text-red-200", "Model problem"],
  } as const;
  const [cls, label] = map[engine.state];
  const detail = "detail" in engine ? engine.detail : "";
  return (
    <span className={`rounded-full px-3 py-1 text-sm font-medium ${cls}`} title={detail} aria-live="polite">
      {label}
      {engine.state === "ready" && detail ? ` · ${detail}` : ""}
    </span>
  );
}

/** "Start with Windows". Windows owns this setting, so read it fresh whenever the window gets focus. */
function StartWithWindows() {
  const [state, setState] = useState<StartupState | null>(null);
  useEffect(() => {
    const load = () => api.startup().then(setState);
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, []);
  if (state === null || state === "unavailable") return null;

  const notes: Partial<Record<StartupState, string>> = {
    off_by_user:
      "Turned off in Windows. To turn it back on, open Windows Settings > Apps > Startup and switch on Spenmanship.",
    on_by_policy: "Set by your organisation.",
    off_by_policy: "Turned off by your organisation.",
  };
  const locked = state in notes;
  return (
    <Toggle
      label="Start with Windows"
      description={notes[state] ?? "Opens quietly in the tray when you sign in, so your shortcut always works."}
      checked={state === "on" || state === "on_by_policy"}
      disabled={locked}
      onChange={(on) => api.setStartup(on).then(setState)}
    />
  );
}

export function SettingsApp() {
  const [overview, setOverview] = useState<Overview | null>(null);
  const [progress, setProgress] = useState<Record<string, DownloadProgress>>({});
  const [modelErrors, setModelErrors] = useState<Record<string, string>>({});
  const [saveError, setSaveError] = useState("");
  const [last, setLast] = useState<DictationResult | null>(null);
  const [tab, setTab] = useState<Tab>("settings");
  const [fixRequest, setFixRequest] = useState(0);

  const refresh = useCallback(() => {
    api.overview().then(setOverview);
  }, []);

  useEffect(() => {
    refresh();
    const subs = [
      listen<EngineStatus>("engine-status", (e) =>
        setOverview((o) => (o ? { ...o, engine: e.payload } : o)),
      ),
      listen<EngineStatus>("llm-status", (e) => setOverview((o) => (o ? { ...o, llm: e.payload } : o))),
      listen<DownloadProgress>("model-download", (e) =>
        setProgress((p) => ({ ...p, [e.payload.id]: e.payload })),
      ),
      listen<DictationResult>("dictation-result", (e) => setLast(e.payload)),
      listen("fix-last", () => {
        setTab("history");
        setFixRequest((n) => n + 1);
      }),
    ];
    const onFocus = () => refresh();
    window.addEventListener("focus", onFocus);
    return () => {
      subs.forEach((s) => s.then((f) => f()));
      window.removeEventListener("focus", onFocus);
    };
  }, [refresh]);

  if (!overview) {
    return <div className="p-8 text-sm text-black/60">Loading…</div>;
  }

  const { settings, hardware, models, engine, llm, microphones } = overview;
  const speechModels = models.filter((m) => m.engine !== "llama");
  const aiModels = models.filter((m) => m.engine === "llama");
  const aiOn = settings.ai_tidy ?? false;
  const update = async (patch: Partial<Settings>) => {
    const next = { ...settings, ...patch };
    setOverview({ ...overview, settings: next });
    try {
      const saved = await api.saveSettings(next);
      setSaveError("");
      setOverview((o) => (o ? { ...o, settings: saved } : o));
    } catch (e) {
      setSaveError(String(e));
      refresh();
    }
  };

  const activeModel = speechModels.find((m) => m.id === settings.model);
  const hasModel = speechModels.some((m) => m.installed);
  const recommended = speechModels.find((m) => m.recommended);

  return (
    <div className="mx-auto max-w-3xl space-y-5 px-6 py-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <img src="/app-icon.svg" alt="" className="h-10 w-10" />
          <div>
            <h1 className="text-xl font-semibold tracking-tight">Spenmanship</h1>
            <p className="text-sm text-black/60 dark:text-white/60">Speak, and it writes. Everything stays on this PC.</p>
          </div>
        </div>
        <StatusChip engine={engine} />
      </header>

      <Tabs tabs={TABS} value={tab} onChange={setTab} />

      {tab === "styles" && <Styles settings={settings} update={update} />}
      {tab === "dictionary" && (
        <Dictionary learn={settings.learn_words} onLearnChange={(learn_words) => update({ learn_words })} />
      )}
      {tab === "snippets" && <Snippets />}
      {tab === "history" && (
        <History
          keep={settings.history_keep}
          onKeepChange={(history_keep) => update({ history_keep })}
          fixRequest={fixRequest}
        />
      )}

      {tab === "settings" && (
      <>

      {!hasModel && recommended && (
        <div className="rounded-2xl border border-amber-300 bg-amber-50 p-5 dark:border-amber-500/40 dark:bg-amber-500/10">
          <h2 className="font-semibold">One step to get going</h2>
          <p className="mt-1 text-sm">
            Spenmanship needs a speech model to turn your voice into text. Download{" "}
            <strong>{recommended.name}</strong> ({formatBytes(recommended.size)}) below. It's a one-off download; after
            that everything works offline.
          </p>
        </div>
      )}

      <Section
        title="Shortcut"
        hint={
          <>
            <strong>Hold</strong> the shortcut while you speak, then let go. Or <strong>tap</strong> it once to talk
            hands-free.
          </>
        }
      >
        <HotkeyField name="dictation shortcut" value={settings.hotkey} onChange={(hotkey) => update({ hotkey })} />
        {saveError && <p className="mt-2 text-sm text-red-700 dark:text-red-300">{saveError}</p>}
        <Toggle
          label="Hands-free stops when I pause"
          description="After you tap the shortcut, a pause of a couple of seconds finishes the dictation. Off: tap again to finish."
          checked={settings.auto_stop}
          onChange={(auto_stop) => update({ auto_stop })}
        />
        <StartWithWindows />
      </Section>

      <Section
        title="Command mode"
        hint={
          <>
            Select some text in any app, <strong>hold</strong> this shortcut and say what to do, such as{" "}
            <em>"make this shorter"</em>, <em>"turn this into bullet points"</em> or <em>"translate to Spanish"</em>.
            The AI model rewrites it in place. Press Ctrl+Z in that app to undo.
          </>
        }
      >
        <Toggle
          label="Use command mode"
          description={
            llm.state === "ready"
              ? "Uses the built-in AI model. Longer text takes a few seconds."
              : "Needs the built-in AI model (see AI tidy-up below)."
          }
          checked={settings.command_mode}
          onChange={(command_mode) => update({ command_mode })}
        />
        {settings.command_mode && (
          <>
            <HotkeyField
              name="command shortcut"
              value={settings.command_hotkey}
              onChange={(command_hotkey) => update({ command_hotkey })}
            />
            {saveError && <p className="mt-2 text-sm text-red-700 dark:text-red-300">{saveError}</p>}
            {overview.hotkey_error && !saveError && (
              <p className="mt-2 text-sm text-amber-700 dark:text-amber-300">
                {overview.hotkey_error} Choose another shortcut with Change.
              </p>
            )}
          </>
        )}
      </Section>

      <Section
        title="Speech model"
        hint={`This PC: ${Math.round(hardware.ram_gb)} GB memory, ${hardware.cpu_threads} CPU threads${
          hardware.gpus.length ? `, ${hardware.gpus.map((g) => g.name).join(", ")}` : ""
        }${hardware.gpu_build ? " (graphics card in use)" : ""}.`}
      >
        <Models
          models={speechModels}
          active={settings.model}
          progress={progress}
          errors={modelErrors}
          onChanged={refresh}
          onError={(id, msg) => setModelErrors((e) => ({ ...e, [id]: msg }))}
        />
      </Section>

      <Section
        title="AI tidy-up"
        hint="A small AI model built into Spenmanship fixes punctuation, removes filler words and handles self-corrections. It runs on this PC; nothing is sent anywhere."
      >
        <Toggle
          label="Tidy my dictation with AI"
          description={
            hardware.tier === "lite"
              ? "This PC has limited memory, so it may be slower. The basic tidy-up below always works."
              : 'Turns "meet at 3, no wait, 4" into "meet at 4". Adds a moment after each dictation.'
          }
          checked={aiOn}
          onChange={(ai_tidy) => update({ ai_tidy })}
        />
        <AiStatus status={llm} on={aiOn} />
        {aiOn && (
          <div className="mt-3">
            <Models
              models={aiModels}
              active={settings.llm_model}
              progress={progress}
              errors={modelErrors}
              onChanged={refresh}
              onError={(id, msg) => setModelErrors((e) => ({ ...e, [id]: msg }))}
            />
          </div>
        )}
      </Section>

      <Section title="Microphone and language">
        <Select
          label="Microphone"
          value={settings.microphone ?? ""}
          options={[
            { value: "", label: "Windows default" },
            ...microphones.map((m) => ({ value: m.id, label: m.name + (m.is_default ? " (default)" : "") })),
          ]}
          onChange={(v) => update({ microphone: v || null })}
        />
        <Select
          label="Language"
          value={settings.language}
          options={LANGUAGES}
          onChange={(language) => update({ language })}
        />
        {activeModel?.english_only && settings.language !== "en" && (
          <p className="text-sm text-amber-700 dark:text-amber-300">
            {activeModel.name} only understands English. Choose a multilingual model for other languages.
          </p>
        )}
      </Section>

      <Section title="Writing" hint="Basic tidy-up rules. These always apply, with or without the AI.">
        <Toggle
          label="Remove filler words"
          description={'Drops "um", "uh", "you know" and repeated words.'}
          checked={settings.remove_fillers}
          onChange={(remove_fillers) => update({ remove_fillers })}
        />
        <Toggle
          label="Spoken punctuation and layout"
          description={'Say "comma", "full stop", "question mark", "new line" or "new paragraph".'}
          checked={settings.spoken_commands}
          onChange={(spoken_commands) => update({ spoken_commands })}
        />
        <Select
          label="Email layout (greeting line, paragraphs, sign-off)"
          value={settings.email_formatting}
          options={[
            { value: "auto", label: "In email apps" },
            { value: "always", label: "Always" },
            { value: "off", label: "Never" },
          ]}
          onChange={(email_formatting) => update({ email_formatting })}
        />
        <Toggle
          label="New paragraph when I pause"
          description="In emails, a long pause after a sentence starts a new paragraph."
          checked={settings.pause_paragraphs}
          onChange={(pause_paragraphs) => update({ pause_paragraphs })}
        />
        <Toggle
          label="Add a space after each dictation"
          description="So the next dictation doesn't run into the last one."
          checked={settings.trailing_space}
          onChange={(trailing_space) => update({ trailing_space })}
        />
        <Toggle
          label="Extra-careful recognition"
          description="A little more accurate, noticeably slower."
          checked={settings.accurate_decoding}
          onChange={(accurate_decoding) => update({ accurate_decoding })}
        />
        <Select
          label="How text is put in"
          value={settings.insert_method}
          options={[
            { value: "paste", label: "Paste (fast, recommended)" },
            { value: "type", label: "Type it out (for apps that block paste)" },
          ]}
          onChange={(insert_method) => update({ insert_method })}
        />
      </Section>

      <Section title="Try it here" hint="Click in the box, hold your shortcut and speak.">
        <label className="sr-only" htmlFor="tryit">
          Practice area
        </label>
        <textarea
          id="tryit"
          rows={6}
          className="w-full rounded-xl border border-black/10 bg-white p-3 text-sm dark:border-white/15 dark:bg-[#16211f]"
          placeholder="Your words will appear here…"
        />
        {last && (
          <p className="mt-2 text-xs text-black/50 dark:text-white/50">
            Last dictation: {(last.audio_ms / 1000).toFixed(1)} s of speech, ready in{" "}
            {(last.total_ms / 1000).toFixed(2)} s{last.ai ? ` (AI tidy-up ${(last.ai_ms / 1000).toFixed(2)} s)` : ""}
            {last.app ? ` · into ${last.app}` : ""}
            {last.style !== "normal" ? ` (${last.style} style)` : ""}
          </p>
        )}
      </Section>
      </>
      )}

      <footer className="pb-4 text-center text-xs text-black/50 dark:text-white/50">
        Free and private. Your voice and words never leave this computer.
      </footer>
    </div>
  );
}
