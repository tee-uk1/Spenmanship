# Spenmanship

Free, private, offline voice dictation for Windows. Hold a shortcut, speak, let go, and your words are typed into whatever app you're using: Gmail, Outlook, Word, Slack, anything.

- **Free.** No accounts, no limits, no paid tier.
- **Private.** Your voice and text never leave your PC. The only time it goes online is when you press "Download" on a speech model.
- **Offline.** Once a model is downloaded, it works without internet.

See [SPEC.md](SPEC.md) for the full plan. This is **Phase 1** (the basic dictation app).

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
- Tap the shortcut instead of holding it to talk hands-free; tap again to finish.

## Settings

All settings are in the Spenmanship window: shortcut, microphone, language, speech model, and how text is tidied. Settings and models are stored in `%LOCALAPPDATA%\app.spenmanship.desktop`. In the Microsoft Store version, Windows keeps them in Spenmanship's private package folder instead (`%LOCALAPPDATA%\Packages\<Spenmanship package>\LocalCache\Local\app.spenmanship.desktop`) and removes them when you uninstall.

## For developers

- `npm run app` runs the app in development mode.
- `npm run msix` builds a test MSIX package for your own PC; `npm run msix:store` builds the one to upload to the Microsoft Store. See [docs/microsoft-store.md](docs/microsoft-store.md).
- `npm test` runs the Rust unit tests (text cleanup, email layout, audio processing, model registry, and a check that nothing except the model downloader uses the network).
- Code layout is described in SPEC.md §3. The Rust backend is in `src-tauri/src`, the UI in `src`.

## Licence

MIT. See [LICENSE](LICENSE). Third-party components are listed in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
