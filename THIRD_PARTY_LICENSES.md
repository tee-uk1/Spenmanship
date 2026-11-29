# Third-party licences

Spenmanship itself is released under the MIT licence. It uses the following third-party components.

## Speech models (downloaded by the user, not bundled yet)

| Model | Source | Licence | Attribution |
|---|---|---|---|
| Whisper base.en, small.en (q5_1), small, large-v3-turbo (q5_0) | OpenAI Whisper weights, converted to GGML by the whisper.cpp project (huggingface.co/ggerganov/whisper.cpp) | MIT | Copyright (c) 2022 OpenAI |

## Libraries compiled into the app

| Component | Licence |
|---|---|
| whisper.cpp / ggml (via `whisper-rs`, `whisper-rs-sys`) | MIT |
| Tauri 2 and its plugins (`tauri`, `tauri-plugin-global-shortcut`) | MIT or Apache-2.0 |
| `cpal` (audio capture) | Apache-2.0 |
| `arboard` (clipboard) | MIT or Apache-2.0 |
| `windows` (Win32 bindings, Microsoft) | MIT or Apache-2.0 |
| `reqwest`, `tokio`, `futures-util` | MIT (reqwest, futures-util: MIT or Apache-2.0) |
| `sha2`, `hex` | MIT or Apache-2.0 |
| `serde`, `serde_json`, `anyhow`, `log`, `env_logger`, `parking_lot`, `once_cell`, `regex` | MIT or Apache-2.0 |
| React, React DOM | MIT |
| Tailwind CSS | MIT |
| Vite, TypeScript (build tools only) | MIT / Apache-2.0 |

## Planned (later phases, not used yet)

| Component | Licence | Notes |
|---|---|---|
| NVIDIA Parakeet TDT 0.6B v3 | CC-BY-4.0 | Attribution required in the app's About screen |
| sherpa-onnx | Apache-2.0 | |
| Silero VAD | MIT | |
| llama.cpp (via `llama-cpp-2`) | MIT | |
| rusqlite / SQLite | MIT / public domain | |
