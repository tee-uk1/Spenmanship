import { invoke } from "@tauri-apps/api/core";

export type Tier = "lite" | "balanced" | "max";
export type InsertMethod = "paste" | "type";
export type EmailFormatting = "auto" | "always" | "off";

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
}

export type EngineStatus =
  | { state: "no_model" }
  | { state: "loading"; detail: string }
  | { state: "ready"; detail: string }
  | { state: "error"; detail: string };

export interface Microphone {
  id: string;
  name: string;
  is_default: boolean;
}

export interface Overview {
  settings: Settings;
  hardware: Hardware;
  models: ModelEntry[];
  engine: EngineStatus;
  microphones: Microphone[];
  models_dir: string;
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
  total_ms: number;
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
};

export function formatBytes(n: number): string {
  if (n >= 1e9) return `${(n / 1e9).toFixed(1)} GB`;
  return `${Math.round(n / 1e6)} MB`;
}
