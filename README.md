# Voxa: free voice dictation for Windows and macOS

**Hold a key. Speak. Let go.** Clean text lands wherever your cursor is.
Use it for essays, code, and talking to your AI. You speak about 3x faster than you type.

## [⬇ Download Voxa](../../releases/latest)

Click the link, then download the Windows ZIP or macOS DMG/ZIP under *Assets*.

## Features

Hold to talk · Hands-free (double-tap to lock) · Auto clean-up · Backtrack ("2, actually 3") · Smart lists · Voice commands ("new line", "press enter") · Command Mode ("Hey Voxa, make this formal") · Styles · Dictionary · Snippets · Any language · Mic picker · Usage bar

## Setup (2 minutes)

### Windows

1. **Unzip** the download and open `Voxa.exe`.
   If Windows shows a blue warning, click **More info**, then **Run anyway**. It shows because the app isn't code-signed.
2. **Paste a free Groq key** into Settings. Get one at [console.groq.com/keys](https://console.groq.com/keys).
3. **Pick your talk key.** Click the Talk key box and press the key you want. That key stops typing while it's bound, so choose one you never use.
4. **Hold the key, speak, release.** Your text pastes at the blinking cursor in any app.

### macOS

1. Open the DMG and drag Voxa to Applications.
2. On first launch, allow Microphone and Accessibility access.
   - Microphone: **System Settings → Privacy & Security → Microphone**
   - Paste at the cursor: **System Settings → Privacy & Security → Accessibility**
3. Paste a free Groq key into Settings, or select a local Whisper engine.
4. Configure a global hotkey. Press it once to start listening and again to stop and paste.

Closing the window keeps Voxa running in the system tray. Right-click the tray icon to quit.

## Privacy

Voxa runs on your computer. Audio is sent to Groq only to be transcribed, using your own key.

## Build it yourself

```
npm install
npm start          # run
npm run dist:win   # build on Windows
npm run dist:mac   # build on macOS
npm run dist:all   # build both platforms
```
