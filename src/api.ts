import { invoke } from "@tauri-apps/api/core";

export type Tier = "lite" | "balanced" | "max";
export type InsertMethod = "paste" | "type";
export type EmailFormatting = "auto" | "always" | "off";
export type HistoryKeep = "forever" | "days30" | "days7" | "off";
export type Style = "normal" | "casual" | "formal" | "raw";
export type LearnWords = "suggest" | "auto_add" | "off";

export interface AppStyle {
  app: string;
  style: Style;
}

export interface Settings {
  hotkey: string;
  microphone: string | null;
  model: string | null;
  language: string;
  tier: Tier | null;
  insert_method: InsertMethod;
  remove_fillers: boolean;
  spoken_commands: boolean;
  email_formatting: EmailFormatting;
  pause_paragraphs: boolean;
  trailing_space: boolean;
  accurate_decoding: boolean;
  ai_tidy: boolean | null;
  llm_model: string | null;
  history_keep: HistoryKeep;
  app_styles_on: boolean;
  app_styles: AppStyle[];
  auto_stop: boolean;
  command_mode: boolean;
  command_hotkey: string;
  learn_words: LearnWords;
  first_run_done: boolean;
}

export interface ModelEntry {
  id: string;
  name: string;
  engine: string;
  file: string;
  size: number;
  english_only: boolean;
  speed: string;
  accuracy: string;
  notes: string;
  license: string;
  installed: boolean;
  bundled: boolean;
  downloading: boolean;
  recommended: boolean;
}

export interface Hardware {
  ram_gb: number;
  cpu_threads: number;
  gpus: { name: string; vram_gb: number }[];
  gpu_build: boolean;
  tier: Tier;
  recommended_model: string;
  recommended_llm: string;
}

export type EngineStatus =
  | { state: "no_model" }
  | { state: "off" }
  | { state: "loading"; detail: string }
  | { state: "ready"; detail: string }
  | { state: "error"; detail: string };

export interface Microphone {
  id: string;
  name: string;
  is_default: boolean;
}

export type StartupState = "on" | "off" | "off_by_user" | "on_by_policy" | "off_by_policy" | "unavailable";

export interface Overview {
  settings: Settings;
  hardware: Hardware;
  models: ModelEntry[];
  engine: EngineStatus;
  llm: EngineStatus;
  microphones: Microphone[];
  models_dir: string;
  hotkey_error: string | null;
}

export interface DownloadProgress {
  id: string;
  downloaded: number;
  total: number;
}

export interface DictationResult {
  raw: string;
  text: string;
  app: string;
  audio_ms: number;
  stt_ms: number;
  ai_ms: number;
  ai: boolean;
  style: Style;
  total_ms: number;
}

export interface DictionaryWord {
  id: number;
  phrase: string;
  sounds_like: string;
}

export interface Snippet {
  id: number;
  trigger: string;
  body: string;
}

export interface HistoryItem {
  id: number;
  created_at: number;
  app: string;
  raw: string;
  text: string;
  audio_ms: number;
  total_ms: number;
  ai: boolean;
}

export interface Suggestion {
  phrase: string;
  sounds_like: string;
}

export interface FixResult {
  suggestions: Suggestion[];
  added: Suggestion[];
}

export interface IndicatorState {
  state: "listening" | "hands_free" | "processing" | "done" | "error";
  message: string;
}

export const api = {
  overview: () => invoke<Overview>("get_overview"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  downloadModel: (id: string) => invoke<void>("download_model", { id }),
  cancelDownload: (id: string) => invoke<void>("cancel_download", { id }),
  deleteModel: (id: string) => invoke<void>("delete_model", { id }),
  selectModel: (id: string) => invoke<void>("select_model", { id }),
  dictionary: () => invoke<DictionaryWord[]>("list_dictionary"),
  addWord: (phrase: string, soundsLike: string) =>
    invoke<DictionaryWord[]>("add_dictionary_word", { phrase, soundsLike }),
  deleteWord: (id: number) => invoke<DictionaryWord[]>("delete_dictionary_word", { id }),
  snippets: () => invoke<Snippet[]>("list_snippets"),
  addSnippet: (trigger: string, body: string) => invoke<Snippet[]>("add_snippet", { trigger, body }),
  deleteSnippet: (id: number) => invoke<Snippet[]>("delete_snippet", { id }),
  searchHistory: (query: string) => invoke<HistoryItem[]>("search_history", { query }),
  deleteHistory: (id: number) => invoke<void>("delete_history", { id }),
  clearHistory: () => invoke<void>("clear_history"),
  fixDictation: (id: number, text: string) => invoke<FixResult>("fix_dictation", { id, text }),
  learnWord: (phrase: string, soundsLike: string) => invoke<void>("learn_word", { phrase, soundsLike }),
  recentApps: () => invoke<string[]>("recent_apps"),
  startup: () => invoke<StartupState>("get_startup"),
  setStartup: (on: boolean) => invoke<StartupState>("set_startup", { on }),
  defaultAppStyles: () => invoke<AppStyle[]>("default_app_styles"),
};

export function formatBytes(n: number): string {
  if (n >= 1e9) return `${(n / 1e9).toFixed(1)} GB`;
  return `${Math.round(n / 1e6)} MB`;
}
