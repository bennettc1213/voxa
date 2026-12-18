# macOS Support

## Outcome
Voxa runs as a native macOS Electron app, can record from the Mac microphone, transcribes dictation, and pastes text at the active cursor after the user grants the required macOS permissions.

## Acceptance checks
- The macOS build produces a runnable DMG or app bundle — custom: macOS package `#mac-package`
- Dictation starts and stops with a registered macOS global hotkey — manual `#mac-hotkey`
- Microphone audio can be recorded and transcribed on macOS — manual `#mac-transcription`
- Text can be copied and pasted into another macOS application — manual `#mac-paste`
- Closing the app window keeps Voxa in the macOS menu bar and Quit exits it — manual `#mac-menu-bar`
- Windows packaging and behavior remain available — custom: package validation `#windows-build`

## Approach
Add a macOS-specific Electron configuration and runtime paths while preserving the Windows implementation.

- Use Electron's `globalShortcut` for a configurable macOS hotkey that starts/stops dictation.
- Use the existing browser microphone capture path for macOS.
- Use `pbcopy` and AppleScript keystroke commands for macOS copy/paste.
- Add a macOS menu-bar tray icon and dock/window behavior that match the platform.
- Package Intel and Apple Silicon builds as DMG or ZIP artifacts.
- Update README and the website FAQ with macOS installation and permission steps.
- On macOS, real hold-key recording is not possible through the existing cross-platform PowerShell listener; the global shortcut will start and stop dictation until a native hold-key implementation is added.

## Decisions
- macOS support is initially delivered through the existing Electron app and Groq/local transcription engines.
- The macOS build requires Microphone and Accessibility permissions.
- macOS package artifacts will be signed and notarized if valid Apple credentials are available in the build environment.
- macOS DMG/ZIP packaging will not block unsigned local builds.

## Tasks
### Plan
- [x] Inspect platform-specific code and build configuration `#inspect-macos-paths`
- [x] Define the macOS runtime and packaging approach `#define-macos-plan`

### Build
- [x] Add macOS Electron packaging configuration `#mac-package-config`
  - [x] Add macOS target scripts `#mac-build-scripts`
  - [x] Add macOS icon and bundle settings `#mac-bundle-settings`
- [x] Add macOS runtime support `#mac-runtime`
  - [x] Register and start/stop a global hotkey `#mac-global-hotkey`
  - [x] Adapt microphone and status handling `#mac-microphone`
  - [x] Adapt paste and selected-text commands `#mac-paste`
  - [x] Adapt menu-bar and window behavior `#mac-menu-bar`
- [x] Update macOS user documentation `#mac-docs`

### Test
- [x] Build the macOS app on macOS `#mac-build-test`
- [ ] Verify hotkey, microphone, transcription, paste, and menu-bar behavior on an actual Mac `#mac-e2e`
- [x] Verify Windows build configuration remains intact `#windows-regression`
