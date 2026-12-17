# Voxa: free voice dictation for Windows

**Hold a key. Speak. Let go.** Clean text lands wherever your cursor is.
Use it for essays, code, and talking to your AI. You speak about 3x faster than you type.

## [⬇ Download for Windows](../../releases/latest)

Click the link, then download **Voxa-Windows.zip** under *Assets*.

## Features

Hold to talk · Hands-free (double-tap to lock) · Auto clean-up · Backtrack ("2, actually 3") · Smart lists · Voice commands ("new line", "press enter") · Command Mode ("Hey Voxa, make this formal") · Styles · Dictionary · Snippets · Any language · Mic picker · Usage bar

## Setup (2 minutes)

1. **Unzip** the download and open `Voxa.exe`.
   If Windows shows a blue warning, click **More info**, then **Run anyway**. It shows because the app isn't code-signed.
2. **Paste a free Groq key** into Settings. Get one at [console.groq.com/keys](https://console.groq.com/keys).
3. **Pick your talk key.** Click the Talk key box and press the key you want. That key stops typing while it's bound, so choose one you never use.
4. **Hold the key, speak, release.** Your text pastes at the blinking cursor in any app.

Closing the window keeps Voxa running in the system tray. Right-click the tray icon to quit.

## macOS

A native macOS version lives in `mac/`. It is the same app, plus a small Swift helper (`mac/voxa-helper.swift`) that replaces the PowerShell parts: the talk key, mic recording, paste at cursor, and the recording pill. Requires macOS 13 or newer.

Build: `npm install`, then `npm run dist:mac`. You get `dist/Voxa-Mac-arm64.dmg` (Apple Silicon) and `dist/Voxa-Mac-x64.dmg` (Intel). For development run `npm run start:mac`. You need the Xcode Command Line Tools (`xcode-select --install`).

1. **First launch:** the app isn't notarized, so right-click Voxa.app and choose **Open**.
2. **Grant Accessibility and Microphone** when asked. Accessibility lets Voxa hear your talk key and paste at your cursor. After installing a new build, remove and re-add Voxa in Accessibility, because the ad-hoc signature changes.
3. **Talk key:** Right Option by default. To use Fn (🌐), click **Use Fn (🌐) key** and set System Settings › Keyboard › "Press 🌐 key to" → **Do Nothing**.
4. **Local Whisper:** `brew install whisper-cpp`, and put a model at `~/whisper/ggml-base.en.bin`.
5. **Debug log:** `~/.voxa/helper.log` (never logs your text). Helper tests: `mac/bin/voxa-helper --selftest`.

## Privacy

Voxa runs on your computer. Audio is sent to Groq only to be transcribed, using your own key.

## Build it yourself

```
npm install
npm start          # run
npm run dist       # build (run on Windows)
```
