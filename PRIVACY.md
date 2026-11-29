# Spenmanship privacy policy

*Last updated: 29 November 2026*

Spenmanship is a free voice dictation app that runs entirely on your own computer.

## What Spenmanship uses

- **Your microphone.** Spenmanship listens only while you hold (or have tapped on) your dictation shortcut. The sound is turned into text on your computer and then thrown away. Recordings are not saved and never leave your computer.
- **The text you dictate.** It is pasted into the app you are typing in. To do that, Spenmanship briefly uses your clipboard and then puts back what was there before. It marks the dictated text so that Windows clipboard history, clipboard syncing across devices and clipboard manager apps leave it out.
- **Command mode.** When you hold the command shortcut, Spenmanship copies the text you've selected (then puts your clipboard back), rewrites it with the built-in AI model on your computer, and pastes the result in its place. The original and the new text are kept in History like any dictation. Copying the selection is an ordinary copy made by that app, so if you use Windows clipboard history or a clipboard manager, the selected text may appear there as any copy would.
- **The app you're in.** Spenmanship checks the name and window title of the app in front, to pick the right style (casual for chat, formal for email) and email layout. It doesn't read what's in that app's window.
- **AI tidy-up.** If it's switched on, a small AI model that comes with Spenmanship tidies your text (punctuation, filler words, self-corrections). The model runs on your computer. Your text is never sent to an AI service or anywhere else.
- **History.** Spenmanship keeps a list of your recent dictations (the text, the time, and the name of the app you dictated into) so you can search and copy them. It's stored only on your computer. You choose how long it's kept (forever, 30 days, 7 days, or not at all; 30 days to start with), and you can delete single entries or all of it at any time.
- **Your dictionary and snippets.** Words, names and saved phrases you add are stored on your computer. When you fix a dictation in History, Spenmanship compares it with what it typed to suggest dictionary words, on your computer.
- **Your settings.** Your shortcut, microphone, language and similar choices are saved in a file on your computer.

## What Spenmanship sends over the internet

Only one thing: when you choose to download a model from inside the app, Spenmanship downloads it from Hugging Face (huggingface.co). That download is a normal web request, so Hugging Face sees your IP address, as any website would. Nothing you say or type is sent. The Microsoft Store version already includes its default models, so it needs no downloads unless you choose an optional one (such as Parakeet).

Spenmanship has no accounts, no analytics, no advertising and no tracking. We don't collect any personal data, so there is nothing for us to share or sell.

## Removing your data

- **History:** delete single dictations, or all of them, from the History tab. Set "Keep" to "Don't keep history" to stop saving new ones.
- **Dictionary and snippets:** remove entries from their tabs.
- **Everything:** if you installed Spenmanship from the Microsoft Store, uninstalling it removes its settings, history, dictionary and downloaded models. Otherwise they are in `%LOCALAPPDATA%\app.spenmanship.desktop`, and you can delete that folder.

## Changes

If a future version changes any of this (for example, an optional feature that keeps recordings to improve accuracy), it will be off unless you turn it on, and this page will be updated first.

## Contact

Questions: leave a comment on the public copy of this policy, https://gist.github.com/tee-uk1/8738e5f1ea5f72f48aa45306ba51f7ce.
