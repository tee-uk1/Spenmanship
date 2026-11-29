# Third-party licences

Spenmanship itself is released under the MIT licence. It uses the following third-party components. Full licence texts for the bundled models and the AI engine are in [packaging/licenses](packaging/licenses) and ship inside the app package.

## Models

Whisper Small (English) and Qwen2.5 1.5B ship inside the Microsoft Store package. The others are optional downloads from inside the app.

| Model | Source | Licence | Attribution |
|---|---|---|---|
| Whisper base.en, small.en (q5_1), small, large-v3-turbo (q5_0) | OpenAI Whisper weights, converted to GGML by the whisper.cpp project (huggingface.co/ggerganov/whisper.cpp) | MIT | Copyright (c) 2022 OpenAI |
| Qwen2.5 1.5B Instruct and 0.5B Instruct (GGUF, Q4_K_M) | Qwen team, Alibaba Cloud (huggingface.co/Qwen) | Apache-2.0 | Copyright Alibaba Cloud. Licence text: packaging/licenses/Qwen2.5-LICENSE.txt. Used unmodified. |
| Parakeet TDT 0.6B v3 (int8 ONNX) | NVIDIA (huggingface.co/nvidia/parakeet-tdt-0.6b-v3), exported to ONNX by the sherpa-onnx project | CC-BY-4.0 | Attribution: packaging/licenses/Parakeet-ATTRIBUTION.txt. Shown with the model in Settings. |

The Qwen2.5 **3B** model is deliberately not offered: it uses the more restrictive Qwen Research licence.

## Libraries in the app

| Component | Licence |
|---|---|
| whisper.cpp / ggml (via `whisper-rs`, `whisper-rs-sys`) | MIT |
| llama.cpp / ggml (via `llama-cpp-2`, `llama-cpp-sys-2`), shipped as `llama.dll` and `ggml*.dll` | MIT (Copyright The ggml authors) |
| sherpa-onnx (via `sherpa-onnx`, `sherpa-onnx-sys`), shipped as `sherpa-onnx-c-api.dll` | Apache-2.0. Licence text: packaging/licenses/sherpa-onnx-LICENSE.txt |
| ONNX Runtime, shipped as `onnxruntime.dll` and `onnxruntime_providers_shared.dll` | MIT (Copyright Microsoft Corporation). Licence text: packaging/licenses/onnxruntime-LICENSE.txt |
| SQLite (via `rusqlite`, compiled in) | Public domain (rusqlite: MIT) |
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
| Silero VAD | MIT | Hands-free auto-stop currently uses Spenmanship's own loudness-based detector |
