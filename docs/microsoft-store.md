# Publishing Spenmanship to the Microsoft Store

The Store version is an MSIX package. Microsoft signs it, so it installs without warnings and Smart App Control doesn't block it. For a free app, nothing here costs money.

## 1. Test the package on your own PC

```powershell
npm run msix
```

This builds the release app, fetches the models that ship inside the package (Whisper Small English and the Qwen2.5 1.5B AI model, about 1.3 GB, checked against their SHA-256; see `scripts/fetch-bundled-models.ps1`), and makes `src-tauri\target\msix\Spenmanship_<version>_x64_test.msix`, signed with a test certificate made on your PC. To install it:

1. Once only, in an **administrator** PowerShell, trust the test certificate:
   ```powershell
   Import-Certificate -FilePath src-tauri\target\msix\Spenmanship_test_certificate.cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople
   ```
2. Install it (a normal PowerShell is fine):
   ```powershell
   Add-AppxPackage src-tauri\target\msix\Spenmanship_0.1.0.0_x64_test.msix
   ```

Spenmanship then appears in the Start menu. Check that the shortcut, dictation, the tray icon and model downloads work. Uninstall it from Settings > Apps before installing a Store build.

On a PC that has already run the development build, the packaged app should find your existing settings and downloaded models in `%LOCALAPPDATA%\app.spenmanship.desktop` (Windows lets packaged apps use AppData folders that already exist). On a new PC it starts with first-run setup and keeps everything in its private package folder.

## 2. Create your developer account (free)

1. Go to https://partner.microsoft.com/dashboard and sign up as an **Individual** developer with your Microsoft account.
2. Verify your identity when asked.

## 3. Reserve the name

In Partner Center: **Apps and games > New product > MSIX or PWA app**, and reserve the name **Spenmanship**.

## 4. Copy the package identity

Open the app in Partner Center, then **Product management > Product identity**. Copy these three values into the `store` section of `packaging/msix/identity.json`:

| Partner Center | identity.json |
|---|---|
| Package/Identity/Name | `identityName` |
| Package/Identity/Publisher | `publisher` |
| Package/Properties/PublisherDisplayName | `publisherDisplayName` |

## 5. Build the Store package

```powershell
npm run msix:store
```

This makes `src-tauri\target\msix\Spenmanship_<version>_x64_store.msix`. It is unsigned on purpose: the Store signs it.

## 6. Fill in the submission

- **Pricing and availability:** Free.
- **Properties:** category *Productivity*. Privacy policy URL: a public link to [PRIVACY.md](../PRIVACY.md). The GitHub repo is private, so either make it public or put the policy somewhere public (for example a public GitHub Gist or the landing page).
- **Age ratings:** answer the questionnaire. Spenmanship has no user-to-user content or purchases.
- **Packages:** upload the `_store.msix` file.
- **Store listing:** description, at least one screenshot (1366×768 or larger) and search terms such as *dictation*, *speech to text*, *voice typing*, *offline*.
- **Submission options:** Partner Center will flag the `runFullTrust` capability. Explain: *"Spenmanship is a desktop dictation app. It needs full trust for a system-wide keyboard shortcut, to paste dictated text into the app the user is typing in, and for its notification-area icon."*

Submit. Certification usually takes a few days.

## Updates

Raise `version` in `src-tauri/tauri.conf.json` (and `package.json` / `Cargo.toml` to match), run `npm run msix:store` again, and upload the new package in a new submission. The Store updates everyone automatically.
