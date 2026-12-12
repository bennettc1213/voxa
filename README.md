# Voxa for Windows and macOS

**Hold a key. Speak. Let go.** Voxa transcribes your speech and pastes the result at your cursor. On a Mac with an Apple keyboard, the talk key is **Fn / Globe**.

## Set up on Mac

1. Unzip the Mac build, move **Voxa.app** to **Applications**, and open it. Choose **arm64** for Apple Silicon or **x64** for Intel. Development builds are ad-hoc signed. If Gatekeeper asks you to review the app, use **System Settings → Privacy & Security → Open Anyway** after attempting to open it.
2. In **System Settings → Keyboard**, set **Press Fn (🌐) key to** to **Do Nothing**. If Apple Dictation or another dictation app uses the same shortcut, change that shortcut.
3. In **Voxa → Settings → Desktop access**, allow the **Microphone**. Enable **Accessibility** for Voxa so it can paste. If the **Fn key listener** still needs access, enable Voxa in **Input Monitoring**. Reopen Voxa if macOS asks. When running from source, macOS may list the app as **Electron**.
4. In **Speech engine**, enter your own [Groq API key](https://console.groq.com/keys) or configure **Local Whisper** with your installed whisper.cpp command and model. The default local command looks for a model at `~/whisper/ggml-base.en.bin`. See the [whisper.cpp setup guide](https://github.com/ggml-org/whisper.cpp#quick-start).
5. Click in a **TextEdit** document, hold **Fn**, speak a sentence, and release. **REC** appears in the menu bar while Voxa records. With hands-free enabled, double-tap Fn to record and tap once to finish.

To check the shortcut without transcribing, hold Fn in **Settings → Behaviour**. The Talk key field changes to **Fn pressed**. **Test paste in 3s** lets you check Accessibility separately. Closing the window keeps the app in the menu bar. Choose **Quit** there to stop it. Some external keyboards handle Fn entirely in firmware. On those keyboards, use the on-screen microphone to start and stop.

## Set up on Windows

1. Download **Voxa-Windows.zip** from the [Windows releases](../../releases/latest), unzip it, and open **Voxa.exe**.
2. Enter your Groq key in Settings or configure your local Whisper command.
3. Click the **Talk key** box, press the key or combo you want, and release. Hold it to talk and release to paste. Right-click the tray icon to quit.

## Features

Hold to talk · Hands-free · Auto clean-up · Backtrack · Smart lists · Voice commands · Command Mode · Styles · Dictionary · Snippets · Language selection · Mic picker · Usage bar

## Privacy

Settings, the Groq key, audio files, and dictation history are stored in your local `~/.voxa` folder. Groq mode sends audio to Groq for transcription. When AI clean-up or Command Mode uses Groq it also sends the relevant text, including selected text for a rewrite. Local Whisper uses the command you configure. On Mac, the Fn listener processes keyboard events locally and reports only Fn transitions and cancellations to Voxa.

## Develop locally or on GitHub

Use Node.js 22.12 or later. On macOS, install the Xcode Command Line Tools with `xcode-select --install`.

```sh
npm ci
npm test
npm start
```

`npm start` builds the native Fn listener on macOS. To package the app for the current Mac, run `npm run dist:mac`. Add `-- --x64` or `-- --arm64` to target the other architecture. On Windows, use `npm run dist`. Build output goes into `dist/`.

To edit online, open the feature branch on GitHub and press **.** to launch the web editor. Commit to that branch. The **Build Voxa for macOS** workflow builds both Mac architectures on GitHub-hosted macOS runners. If Actions is disabled in your fork, enable it under **Actions**. Download the matching artifact from a successful run and unzip it to find the app archive. Testing the physical Fn key, microphone permissions and cross-app paste requires a Mac.
