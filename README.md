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

## Run fully local (no API key)

Voxa can transcribe and clean up entirely on your machine:

1. **Local Whisper.** In Settings pick **Local Whisper** and press **Detect local Whisper**. Voxa looks for:
   - **whisper.cpp** — a `whisper-cli` binary on your PATH with a `ggml-*.bin` model in `~/whisper`, `~/whisper.cpp/models` or `~/.cache/whisper.cpp`, or
   - **faster-whisper** — `pip install faster-whisper` plus any Whisper model already in your Hugging Face cache (or run `huggingface-cli download Systran/faster-whisper-base`).

   It fills in the Local command for you and writes a small helper to your Voxa folder. Any other command that prints a transcript and accepts `{file}` (16 kHz WAV) keeps working too.
2. **Local AI clean-up + Command Mode (optional).** Install [Ollama](https://ollama.com), pull a chat model (`ollama pull qwen2.5:7b`), then in Settings press **Detect Ollama**. That fills the endpoint (`http://127.0.0.1:11434/v1/chat/completions`) and picks a model. Any OpenAI-compatible `/v1/chat/completions` server works — LM Studio, llama.cpp server, vLLM. Without it, Local Whisper still works with plain regex clean-up.

## Privacy

Voxa runs on your PC. With the Groq engine, audio is sent to Groq only to be transcribed, using your own key. With Local Whisper (and an optional local AI endpoint) nothing leaves your device.

## Build it yourself

```
npm install
npm start          # run
npm run dist       # build (run on Windows)
```
