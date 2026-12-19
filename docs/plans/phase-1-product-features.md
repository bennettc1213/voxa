# Voxa Phase 1 Product Features

## Outcome
Voxa becomes more personal and context-aware by applying app-specific writing profiles, remembering confirmed corrections, supporting project dictionaries, improving conversational text editing, and supporting native hold-to-talk on macOS.

## Acceptance checks
- A user can create a profile for a foreground app and Voxa uses that profile for later dictation — e2e: app-persona `#app-persona`
- A confirmed spoken-to-written correction is offered and remembered, and it applies in later dictations — e2e: correction-memory `#correction-memory`
- Project dictionaries override or supplement personal dictionaries with predictable precedence — unit: project-dictionary `#project-dictionary`
- A user can import or export personal and project dictionary entries without losing entries — manual `#dictionary-transfer`
- Command Mode can perform common natural-language edits such as shorten, translate, fix grammar, and preserve code terms — e2e: natural-edit `#natural-edit`
- Holding Voxa's configured key on macOS starts dictation and release pastes the result — manual `#mac-hold-key`
- Existing Windows hold-key behavior and global hotkey behavior remain available — custom: platform-regression `#platform-regression`

## Approach
Extend the existing Electron shell and in-app state model rather than replacing the dictation pipeline.

### Per-app personas
- Detect the active app on Windows and macOS.
- Store named profiles containing a style prompt, tone instructions, and optional language.
- Match the active app by bundle identifier or executable name.
- Fall back to the selected global style.
- Add a simple profile editor to the existing Style view.
- Start with curated defaults for Cursor, Slack, email, Messages, and generic apps.

### Correction memory
- Add accepted correction suggestions after dictation.
- Store a heard-as/written-as pair after a person confirms it.
- Apply personal corrections before AI cleanup and again after AI output.
- Keep confidence and source metadata so users can undo or disable learned entries.
- Prevent automatic corrections from changing explicit code terms or URLs unexpectedly.

### Project dictionaries
- Extend dictionary storage with personal and project scopes.
- Resolve precedence as project entries, personal entries, then built-in defaults.
- Allow project dictionaries to live inside an optional project folder or local data file.
- Add manual project activation and export/import controls.
- Keep dictionary changes local; do not infer or upload project context.

### Natural-language editing
- Preserve the existing `Hey <wake phrase>` command syntax.
- Add direct editing intents for shorter, longer, formal, casual, grammar-only, translate, and code-safe rewrites.
- Avoid an unsafe cross-app undo control; paste rewrites only in the existing Command Mode flow.
- Show the rewrite result in history after paste.
- Retain the existing behavior of inserting new text when no text is selected.

### macOS hold-key
- Use a native macOS event hook to distinguish key-down and key-up.
- Keep Electron's `globalShortcut` path as the fallback press-to-start/stop mode.
- Request only the existing required Accessibility and Microphone permissions.
- Match Windows behavior: hold to record, release to transcribe and paste.
- Preserve double-tap hands-free behavior where possible.

## Decisions
- Phase 1 is implementation work inside the existing Electron application, not a new service.
- Active-app detection is local and does not upload window titles or clipboard contents.
- Corrections are recorded only after explicit confirmation.
- Project dictionaries are opt-in and remain user-controlled.
- macOS hold-key support may be platform-specific; the global hotkey remains the fallback.
- Long-term cloud sync, mobile support, meeting notes, and team shared accounts are outside Phase 1.

## Tasks
### Plan
- [x] Review competitor capabilities and identify Phase 1 scope `#phase1-scope`
- [x] Inspect Voxa settings, dictation, editing, and platform hooks `#phase1-code-review`
- [x] Finalize Phase 1 data model and permission boundaries `#phase1-data-model`

### Build
- [~] Fix release review findings `#release-review-fixes`
  - [x] Preserve the clipboard through Command Mode selection capture and paste `#clipboard-preservation`
  - [x] Gate macOS hold-key support on arm64 and preserve global hotkey fallback `#arm64-key-fallback`
  - [-] Cross-app rewrite undo — unsafe and removed `#rewrite-undo-scope`
  - [x] Reject unchanged clipboard contents as an empty selection `#selection-detection`
  - [x] Restore the clipboard on selection-probe failures `#selection-probe-cleanup`
  - [x] Preserve whitespace in real selected text `#selection-whitespace`
  - [x] Publish the macOS package in the key-listener-supported x64 architecture `#mac-x64-package`
- [x] Add app-aware personas `#app-personas`
  - [x] Detect active app on Windows and macOS `#active-app-detection`
  - [x] Store profile prompts and app match rules `#persona-storage`
  - [x] Add persona selection and editing UI `#persona-ui`
  - [x] Apply the matched persona during cleanup `#persona-wiring`
- [x] Add correction memory `#correction-memory`
  - [x] Detect and offer a correction after dictation `#correction-suggestion`
  - [x] Persist confirmed corrections locally `#correction-storage`
  - [x] Add undo, disable, and remove controls `#correction-controls`
  - [x] Apply corrections with URL and code safeguards `#correction-safeguards`
- [x] Add project dictionaries `#project-dictionaries`
  - [x] Add personal/project scope to stored entries `#dictionary-scopes`
  - [x] Implement precedence and conflict handling `#dictionary-precedence`
  - [x] Add project activation and import/export UI `#dictionary-ui`
- [x] Improve natural-language editing `#natural-editing`
  - [x] Add common rewrite intents `#rewrite-intents`
  - [x] Add before/after result handling and safe rewrite confirmation `#rewrite-preview`
  - [x] Preserve code terms and URL handling `#rewrite-safeguards`
- [x] Add native macOS hold-key support `#mac-hold-key`
  - [x] Implement macOS key-down/key-up capture `#mac-key-hook`
  - [x] Route hold events into recording lifecycle `#mac-hold-wiring`
  - [x] Preserve global hotkey fallback and permissions messaging `#mac-hold-fallback`

### Test
- [x] Retest reviewed desktop IPC and clipboard behavior `#release-review-retest`
- [x] Test app persona creation and active profile UI `#app-persona-e2e`
- [x] Test correction-memory import and review UI `#correction-e2e`
- [x] Test project dictionary import and UI transfer `#project-dictionary-test`
- [ ] Test common natural-language edits and rewrite results `#natural-edit-e2e`
- [ ] Test macOS hold-key behavior with required permissions `#mac-hold-e2e`
- [x] Run Windows regression and macOS package builds `#phase1-platform-regression`
