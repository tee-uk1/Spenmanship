# Spenmanship

Free, private, offline voice dictation for Windows. Hold a shortcut, speak, let go, and your words are typed into whatever app you're using: Gmail, Outlook, Word, Slack, anything.

- **Free.** No accounts, no limits, no paid tier.
- **Private.** Your voice and text never leave your PC. The only time it goes online is when you press "Download" on a speech model.
- **Offline.** Once a model is downloaded, it works without internet.

See [SPEC.md](SPEC.md) for the full plan. Phases 1–3 are done, and version 0.1.1 has been submitted to the Microsoft Store (see [docs/microsoft-store.md](docs/microsoft-store.md)).

---

## How to run it

You only need to do steps 1–3 once.

### 1. Turn off Smart App Control (only if Windows blocks the build)

Spenmanship is built on your own PC, and the programs created during the build aren't signed by a company. Windows 11's **Smart App Control** blocks any unsigned program, so the build fails with *"An Application Control policy has blocked this file"*.

To fix it: open **Windows Security** → **App & browser control** → **Smart App Control settings** → choose **Off**.

> On some Windows versions, once Smart App Control is off you can't switch it back on without resetting Windows. Your normal antivirus (Microsoft Defender) keeps working either way.

### 2. Get the project

Download or clone this folder, for example to `Documents\GitHub\Spenmanship`.

### 3. Install the build tools

Open **PowerShell** in the project folder (in File Explorer, open the folder, click the address bar, type `powershell`, press Enter) and run:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\setup-windows.ps1
```

This installs Rust, the C++ build tools, CMake, LLVM and Node.js if they're missing. Click **Yes** if Windows asks for permission. It can take 10–30 minutes the first time.

If you have a graphics card and want faster recognition, add `-Gpu` to also install the Vulkan SDK.

### 4. Start Spenmanship

Close PowerShell, open a **new** PowerShell window in the project folder, and run:

```powershell
npm run app
```

The first start compiles everything and takes several minutes. Later starts are quick. (With a graphics card set up: `npm run app:gpu`.)

### 5. First use

1. The Spenmanship window opens. Under **Speech model**, press **Download** on the recommended model.
2. When the status at the top says **Ready**, click into any text box (an email, a document, the "Try it here" box).
3. **Hold `Ctrl + Shift + Space`**, speak, and let go. Your words appear where the cursor is.

Closing the window keeps Spenmanship running in the system tray (bottom-right of the taskbar). Right-click the tray icon to quit.

---

## Dictating an email

- Start with a greeting: *"Hi Sam, I hope you're well…"*. In Outlook and Gmail the greeting goes on its own line automatically.
- Say **"new paragraph"** to start a new paragraph. Pausing for a second or so after a sentence also works.
- End with a sign-off: *"…Thanks, Travis."* It goes on its own lines at the bottom.
- Spoken punctuation works too: "comma", "full stop", "question mark", "exclamation mark", "new line".
- Tap the shortcut instead of holding it to talk hands-free. It stops by itself when you pause for a couple of seconds (or switch that off and tap again to finish).
- Change your mind mid-sentence and the AI tidy-up keeps only the correction: *"…on Tuesday, no wait, Wednesday"* becomes *"…on Wednesday"*.

## AI tidy-up, dictionary and snippets

- **AI tidy-up.** A small AI model (Qwen2.5) built into Spenmanship fixes punctuation, removes filler words and handles self-corrections. It runs on your PC, inside Spenmanship, with no separate program or service. If it's ever unsure, Spenmanship types the basic tidied version instead. In development builds, download the AI model from the **Settings** tab; the Microsoft Store version includes it.
- **Dictionary.** Add names, jargon and acronyms (and optionally what they get misheard as). Spenmanship listens out for them and spells them your way.
- **Snippets.** Dictate a short phrase on its own, such as *"my address"*, and Spenmanship types the saved text instead.
- **History.** Search, copy or delete past dictations. They're kept on your PC for 30 days by default; change that, or turn history off, on the History tab.

## Styles, command mode and learning from fixes

- **Styles.** Spenmanship writes to suit the app you're in: *casual* in chat apps (no full stop at the end of a one-line message), *formal* in email ("don't" becomes "do not"), and *raw* in code editors (exactly your words, no AI rewrite). Change which app gets which style on the **Styles** tab.
- **Command mode.** Select text in any app, hold the command shortcut (**Ctrl+Alt+Space** unless another app already uses it; Settings shows which) and say what to do: *"make this shorter"*, *"turn this into bullet points"*, *"translate to Spanish"*. The built-in AI model rewrites it in place. Press Ctrl+Z in that app to undo.
- **Learning from fixes.** If Spenmanship gets a name wrong, click **Fix** next to the dictation in History (or choose **Fix last dictation** from the tray icon) and correct it. Spenmanship offers to add the names and terms you corrected to your dictionary, so they're right next time.
- **Parakeet.** An optional speech model (NVIDIA Parakeet, 670 MB download) that's about twice as fast as Whisper on an ordinary laptop and very accurate, for English and 24 other European languages.

## Settings

All settings are in the Spenmanship window: shortcut, microphone, language, speech model, AI tidy-up, and how text is tidied. Settings, models, history, the dictionary and snippets are stored in `%LOCALAPPDATA%\app.spenmanship.desktop`. In the Microsoft Store version, Windows keeps them in Spenmanship's private package folder instead (`%LOCALAPPDATA%\Packages\<Spenmanship package>\LocalCache\Local\app.spenmanship.desktop`) and removes them when you uninstall.

The Microsoft Store version also **starts with Windows**, quietly in the tray, so your shortcut works straight after a restart. Switch it off under Settings → Shortcut → **Start with Windows**, or in Windows Settings → Apps → Startup. (The development build doesn't start with Windows.)

## For developers

- `npm run app` runs the app in development mode.
- `npm run msix` builds a test MSIX package for your own PC; `npm run msix:store` builds the one to upload to the Microsoft Store. See [docs/microsoft-store.md](docs/microsoft-store.md).
- `npm test` runs the Rust unit tests (text cleanup, email layout, AI tidy-up safety checks, styles, command mode, learning from fixes, hands-free auto-stop, dictionary, snippets, history database, audio processing, model registry, and a check that nothing except the model downloader uses the network).
- `cargo run --release --example llm_check -- <whisper.bin> <llm.gguf> [audio.wav]` (in `src-tauri`) runs both models on sample sentences and prints the AI tidy-up and its timing.
- `cargo run --release --example transcribe -- <whisper.bin | parakeet-folder> <audio.wav> [--email]` (in `src-tauri`) runs one speech model on a recording and prints the text and timing.
- llama.cpp is built as DLLs (`llama.dll`, `ggml*.dll`) that `build.rs` copies next to the exe, because whisper.cpp and llama.cpp each contain ggml and can't both be linked statically. sherpa-onnx (Parakeet) also comes as DLLs (`sherpa-onnx-c-api.dll`, `onnxruntime*.dll`), downloaded prebuilt at build time, because its static build uses a different C runtime. Any package must ship all these DLLs next to `spenmanship.exe` (the MSIX script does). The MSI from `tauri build` doesn't include them yet.
- Code layout is described in SPEC.md Â§3. The Rust backend is in `src-tauri/src`, the UI in `src`.

## Licence

MIT. See [LICENSE](LICENSE). Third-party components are listed in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
