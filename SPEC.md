# Project Spec: Free, Local-First Voice Dictation App

> Product name: **Spenmanship** (replaces the `APPNAME` placeholder from the original spec).
> Working agreement: build Phase 1, then ask before moving to each next phase.

---

## 0. Ground rules (read first)

1. **Original product, original brand.** Never use the name, logo, wording, screenshots, icons, colours or UI layouts of any existing dictation product. All UI copy, icons and visual design must be written fresh for Spenmanship. Competing on *features* is fine; copying *expression* is not.
2. **Free, with no limits.** No accounts, no paywalls, no usage caps, no "pro" tier. Every feature works offline on the user's machine.
3. **Private by default.** Audio and text never leave the device. No telemetry. The only network calls are optional model downloads, and each one has to be started by the user.
4. **Do not train a speech model from scratch.** It needs thousands of hours of labelled audio and serious GPU time, and the result would still be worse than existing open models. Use pretrained open-weight models. Personalise them with a custom vocabulary, a correction pass and per-user settings (see §4).
5. **Check licences.** Before bundling or downloading any model or library, check its licence and record it in `THIRD_PARTY_LICENSES.md`, including any attribution it requires. Release Spenmanship itself under MIT or Apache-2.0.

---

## 0.5 Decisions already made

- **Personal project.** Version 1 is for me and one friend. Public distribution may come later, so keep the code clean, the branding original and every dependency recorded in `THIRD_PARTY_LICENSES.md`.
- **Windows 10/11 only for v1.** No macOS or mobile work until v1 is done. Keep OS-specific code behind traits/modules so macOS can be added later.
- **I don't code. Claude Code writes and debugs everything.** Explain any manual step in plain English and keep the number of manual steps small.
- **Unsigned builds are fine.** Skip code signing and polished installers for now; a dev build or an unsigned `.msi` is OK.
- **Hardware: the average PC.** Design and test for an ordinary 8–16 GB Windows laptop with integrated graphics and no dedicated GPU. Every core feature must work well there. Use a GPU if one exists, but never require one. See §1.5 (performance tiers).
- **One self-contained app.** One installer, one app, nothing else to install or run:
  - Speech engine, LLM engine, VAD and noise suppression all compiled into the Spenmanship binary
  - The **default speech model and default small LLM are bundled in the installer**, so it works fully offline from the first launch. Expect an installer of roughly 2–3 GB. Larger or extra models are optional downloads from inside the app
  - Statically link the C runtime; rely only on what ships with Windows 10/11 (WebView2 included)
  - The experimental fine-tune trainer (§2) uses an **embedded Python runtime stored inside Spenmanship's own folder**, installed with or downloaded by the app, invisible to the user. Never use the system Python
  - No external services (no Ollama, no Docker, no separate servers). Uninstalling Spenmanship removes everything, with an option to keep or delete my data
- **Meeting consent is the user's responsibility.** No forced consent prompts; just a visible "recording" state so I know it's on.

## 1. Tech stack

| Layer | Choice | Why |
|---|---|---|
| Desktop shell | **Tauri 2** (Rust backend + web UI) | Small binaries, native performance, works on macOS, Windows and Linux |
| UI | React + TypeScript + Tailwind | Fast to build; Claude Code handles it well |
| Speech-to-text (default) | **whisper.cpp** via the `whisper-rs` crate | Works in about 100 languages, runs on CPU or GPU (Metal/CUDA/Vulkan), MIT licence |
| Speech-to-text (fast English/EU option) | **NVIDIA Parakeet TDT 0.6B v3** via `sherpa-onnx` | More accurate and much faster than Whisper on CPU for English and major European languages. CC-BY-4.0, so attribution is needed |
| Voice activity detection | Silero VAD (ONNX) | Trims silence and enables hands-free mode |
| Text cleanup / commands | **llama.cpp** via the `llama-cpp-2` crate, with a small instruct model (1–4B, GGUF, quantised) | Removes filler words, fixes punctuation, handles edit commands, writes summaries |
| Storage | SQLite via `rusqlite` | History, dictionary, snippets, settings |
| Audio capture | `cpal` (mic). System audio: ScreenCaptureKit (macOS), WASAPI loopback (Windows), PipeWire (Linux) | Needed for meeting transcription |
| Text insertion | Clipboard write + simulated paste (`enigo`), then restore the previous clipboard. Fall back to typed keystrokes | Works in nearly every app |
| Global hotkeys | `tauri-plugin-global-shortcut` | Push-to-talk from anywhere |

Model choice must sit behind a `SpeechEngine` trait, so new open models can be added later without rewriting the app.

The LLM sits behind an `LlmEngine` trait. The only backend is **embedded llama.cpp**, compiled into Spenmanship: no separate install, no background service, no open ports. Models are GGUF files managed by Spenmanship.

### Windows specifics (v1)
- UI runs in WebView2, which is preinstalled on Windows 10/11
- Text insertion via `SendInput` (clipboard + Ctrl+V, then restore the clipboard); fall back to typed Unicode keystrokes for apps that block paste
- Foreground app detection via `GetForegroundWindow` + process name
- System audio for meetings via WASAPI loopback
- Surrounding-text context via Windows UI Automation
- GPU acceleration: Vulkan build of whisper.cpp / llama.cpp (works on NVIDIA, AMD and Intel GPUs); CPU fallback always available
- **Toolchain setup:** whisper-rs and llama.cpp bindings need Rust, the MSVC Build Tools, CMake and LLVM/clang. Write `scripts/setup-windows.ps1` that checks for and installs these (via `winget`), and a `README` section "How to run it" that a non-coder can follow step by step

## 1.5 Performance tiers (balanced by default)

Spenmanship detects RAM and GPU on first run, picks a tier, and lets the user change it.

| Tier | Typical machine | Speech model | Cleanup |
|---|---|---|---|
| **Lite** | 8 GB, no GPU | Parakeet TDT 0.6B v3 int8 (English/EU) or Whisper base/small (other languages) | Rule-based: filler-word removal, self-correction patterns, spoken commands. No LLM |
| **Balanced** (default on 16 GB) | 16 GB, any GPU or a fast CPU | Parakeet v3 or Whisper large-v3-turbo (quantised) | Small LLM (~1–2B, Q4) for cleanup and auto-structure |
| **Max** | 16 GB+ with a decent GPU | Best available model | Larger LLM (~3–4B) for command mode, rewrites and summaries |

Lite mode is a first-class mode, not a degraded one: dictation must be accurate and fast there too. Features that need the LLM say so clearly in settings rather than failing silently.

---

## 2. Feature list (everything free)

### Core dictation
- [ ] Global hotkey: **hold to talk** (push-to-talk) and **tap to toggle** (hands-free with VAD auto-stop)
- [ ] Small floating indicator showing listening, processing and done states, with a live audio level meter
- [ ] Transcribed text inserted at the cursor in **any app**
- [ ] About 100 languages, with auto-detect or a pinned language
- [ ] **Quiet / whisper mode**: picks up low-volume speech in shared spaces. Use input gain normalisation (AGC), a lower VAD threshold and noise suppression (e.g. RNNoise). Toggle it in the indicator, or switch it on automatically when input level stays low
- [ ] Unlimited dictation length and count
- [ ] Works fully offline after the model download

### AI cleanup (local LLM, can be switched off)
- [ ] Remove filler words ("um", "uh", "like", "you know")
- [ ] Fix punctuation, capitalisation and paragraphing
- [ ] Handle spoken self-corrections ("meet at 3, no wait, 4" → "meet at 4")
- [ ] Spoken formatting ("new paragraph", "bullet point", "comma")
- [ ] **Auto-structure**: the LLM infers paragraphs, bullet lists and numbered lists from natural cues ("first… second… and finally…", listing several items) without explicit commands. Output Markdown or plain text depending on the target app
- [ ] **Per-app styles**: detect the foreground app and apply a tone preset (casual for chat apps, formal for email, raw for code editors). Users can edit and add presets
- [ ] **Surrounding-text context**: where the OS allows it (macOS Accessibility API, Windows UI Automation), read the text around the cursor, so the app can match names already on screen, continue the tone and avoid duplicate capitals or punctuation. Off unless the user turns it on; the text is used for that dictation only and never saved
- [ ] Toggle between three modes: raw transcript, light cleanup, full rewrite

### Developer mode
- [ ] Auto-enabled when the foreground app is a code editor or terminal (VS Code, Cursor, Windsurf, JetBrains, Terminal, iTerm, Windows Terminal)
- [ ] Spoken casing: "camel case user id" → `userId`, "snake case user id" → `user_id`, plus kebab, Pascal and SCREAMING_SNAKE
- [ ] Spoken symbols and CLI: "dash dash force", "pipe", "open paren", "git push origin main"
- [ ] Bundled tech-vocabulary pack (frameworks, cloud services, languages, common CLI tools) merged into the dictionary. Users can switch it off
- [ ] **File tagging in AI code editors**: the user links a project folder (or Spenmanship reads it from the editor's window title) and Spenmanship indexes the file names. When a spoken word fuzzy-matches a file name, insert the editor's file-mention syntax (e.g. `@filename`). Verify each editor's current mention syntax at build time, because it changes

### Command mode
- [ ] Separate hotkey: the user selects text, holds the key and speaks an instruction ("make this shorter", "translate to Spanish", "turn into bullet points"). The local LLM rewrites the selection in place
- [ ] Undo restores the original text

### Personalisation (this is how the app "learns" names and jargon without training a model)
- [ ] **Personal dictionary**: names, jargon, acronyms, with optional "sounds like" spellings
  - Fed to Whisper as the initial prompt and to Parakeet as hotwords
  - Also passed to the cleanup LLM as "preferred spellings"
- [ ] **Auto-suggest dictionary entries**: if the user edits inserted text within ~30 s (detect via an accessibility API where available, or offer a "fix last dictation" box), diff the before and after text and suggest adding corrected words to the dictionary. Setting: **suggest** (default) or **auto-add** without asking
- [ ] **Snippets**: a spoken trigger phrase expands to saved text (e.g. "my address" → full address; "calendar link" → URL)

### Learning my voice and accent
Three layers, cheapest first. Layers 1 and 2 are always on; layer 3 is opt-in.

1. **Misheard-word fixes (instant, any machine).** When I correct the same mistake repeatedly (e.g. "Travis" → "Travers"), learn a rule: replacement plus a dictionary entry. Show learned rules in settings so I can delete bad ones.
2. **Voice profile from history (opt-in to keep audio).** With my permission, save the audio of each dictation alongside the *final corrected text*. These pairs are the training data for layer 3. Stored locally only, deletable, with a size cap.
3. **"Tune to my voice", built for an average PC** (8–16 GB RAM, integrated graphics, no dedicated GPU). Everything here must run on that machine:
   - **Enrolment + model match:** an optional 10-minute session reading on-screen sentences (my dictionary words, numbers, tricky sounds). Spenmanship runs every installed speech model on those recordings and **picks the one most accurate for my voice and accent**, measured by word error rate. This is cheap and often the biggest win.
   - **Mic calibration:** during enrolment, measure my mic's level and background noise; set gain, noise suppression and VAD thresholds to match.
   - **Personal language model:** build a small n-gram model (KenLM-style) from my own corrected dictations and optional sample writing I give it. Use it to bias recognition towards words and phrases I actually say (hotwords for Parakeet via sherpa-onnx, prompt + rescoring for Whisper). Rebuilds in seconds on CPU.
   - **Experimental, overnight only:** LoRA fine-tune of a *small* Whisper model on my saved pairs (30–60 min of audio), on CPU. Off by default. Estimate the time before starting, run when the PC is idle and plugged in, and allow pause/resume. If a capable GPU is ever detected, offer the same thing on larger models, much faster.
   - **Prove it's better before switching:** hold back 10% of my recordings and compare word error rate for any change (model choice, LM, fine-tune) against the current setup. Only switch if it wins, and keep "undo / use default" one click away.
   - Re-run the checks as more data builds up (offer monthly).

### History
- [ ] Every dictation saved locally with timestamp, app, raw text and cleaned text
- [ ] Search, copy, re-insert, delete
- [ ] Retention is user-configurable (forever / 30 days / 7 days / never save)
- [ ] Export to Markdown, JSON or CSV

### Meeting notes
- [ ] Record mic and system audio together, with live or after-the-fact transcription
- [ ] Speaker diarization ("Speaker 1 / Speaker 2"), using the sherpa-onnx diarization models
- [ ] Local LLM summary: key points, decisions, action items
- [ ] Export to Markdown or copy, so users can paste it into any AI chat tool
- [ ] Unlimited meetings and unlimited history
- [ ] Visible "recording" state in the tray icon and indicator while a meeting is being captured. No consent prompts; telling participants is the user's responsibility

### Floating scratchpad
- [ ] Hotkey opens a small always-on-top notepad; dictate or type into it
- [ ] Notes saved locally (Markdown files in a user-chosen folder), searchable from History
- [ ] Cross-device sync with no server: point the scratchpad folder at a synced folder (iCloud Drive, Dropbox, Google Drive, Syncthing)

### Usage stats
- [ ] Local-only dashboard: words dictated, speaking speed (WPM), estimated time saved versus typing, top apps, streaks
- [ ] Optional team view: each member opts in to write an anonymised daily summary to the shared folder, and Spenmanship aggregates the summaries. Off by default

### Team features, done the free way
- [ ] Export and import the dictionary and snippets as a `.json` file
- [ ] Optional **"shared folder sync"**: point Spenmanship at a folder (Dropbox, Google Drive, a network share, a git repo) and it merges a shared dictionary and snippets from there. No server needed
- [ ] Admin defaults for organisations: a `policy.json` file in a known location (deployable by IT/MDM) that can lock settings, e.g. force "never save history"

### Settings and models
- [ ] First-run wizard: microphone permission, accessibility permission (macOS), hotkey choice, model download
- [ ] Model manager: list available models with size, speed and accuracy notes; download with progress and **SHA-256 verification**; delete models
- [ ] Hardware auto-detect that recommends a model size (e.g. small model on 8 GB laptops, larger on Apple Silicon or with a GPU)
- [ ] Launch at login, light and dark theme, microphone picker

---

## 3. Architecture

```
src-tauri/
  audio/        capture (mic, system), resampling to 16 kHz mono, VAD
  stt/          SpeechEngine trait; whisper.rs; parakeet.rs
  llm/          cleanup.rs, command.rs, summarise.rs, prompt templates
  insert/       clipboard paste + keystroke fallback, per-OS
  context/      foreground-app detection, per-OS
  store/        SQLite schema + migrations
  models/       download manager, checksum, registry.json
  hotkeys/
src/            React UI: tray menu, indicator overlay, settings, history, meetings
```

Pipeline: hotkey → capture → VAD trim → STT (with dictionary prompt) → snippet expansion → LLM cleanup (with app style + dictionary) → insert → save to history.

Latency target: **under 1.5 s** from key release to inserted text for a 10-second dictation on a 2021-era laptop using the default small model. Run STT and the LLM on a background thread; never block the UI.

---

## 4. Build phases

**Phase 1 — MVP (Windows only)**
Setup script → hotkey push-to-talk → speech model (Parakeet or Whisper, per tier) → rule-based filler removal → insert at cursor → floating indicator → basic settings → model download with checksum.
*Done when:* I can dictate **a full email** (greeting, 2–3 paragraphs, sign-off) into Gmail in a browser and into Outlook, and it comes out accurate, with correct punctuation and paragraphs, needing at most one or two small fixes.

**Phase 2 — Cleanup and personalisation**
Local LLM cleanup, filler removal, self-corrections, dictionary (STT prompt + LLM), snippets, history with search.

**Phase 3 — Smarts**
Per-app styles, command mode, auto-suggested dictionary entries, Parakeet engine option, hands-free VAD mode.

**Phase 3.5 — Learning my voice**
Misheard-word rules, opt-in audio saving, enrolment, best-model-for-my-voice selection, mic calibration, personal language model, before/after accuracy check. Experimental CPU fine-tune last.

**Phase 4 — Meetings**
System audio capture, diarization, summaries, export.

**Phase 5 — Sharing with a friend**
Shared-folder sync, unsigned `.msi` installer, simple auto-update via GitHub Releases. **v1 ends here.**

**After v1 — Distribution and other platforms**
macOS (then Linux), policy.json for organisations, code signing, polished installers.

**After v1 (optional, hard) — Mobile**
Android custom keyboard (IME) and iOS keyboard extension. Warn me before starting: iOS keyboard extensions have tight memory limits, so on-device models must be tiny. Plan this separately.

---

## 5. Quality bar

- Unit tests for snippet expansion, dictionary merging, the diff-to-suggestion logic and prompt building
- Integration test: feed bundled public-domain WAV samples through the pipeline and check word error rate stays below a threshold
- LLM cleanup must **never invent content**. Add tests that the output keeps all names, numbers and facts from the input. If the LLM output differs too much from the input (e.g. edit distance > 40% in light mode), fall back to the raw transcript
- Accessibility: whole UI keyboard-navigable, screen-reader labels, respects reduced motion
- No network calls except user-started model downloads. Add a test or lint that flags any new HTTP client usage

---

## 6. Website (optional, later)

A simple static landing page for Spenmanship with original copy and design: what it does, "Free. Private. Offline.", download buttons per OS, a FAQ and a link to the GitHub repo. There's no pricing table because there's nothing to sell. An optional "Sponsor" or donate link is fine.
