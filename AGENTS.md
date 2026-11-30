# Development rules

- Keep mono.notepad a native Rust and Iced desktop editor. Target Windows 10 and Windows 11 x64 first and isolate system-specific behavior in `src/platform/`.
- Follow [SPEC.md](SPEC.md) and [DESIGN.md](DESIGN.md). Prioritize editing and safe file handling. Add dependencies and interface elements only when they address a product requirement.
- Preserve UTF-8 BOM and line endings, including mixed line endings. Replace files only after preparing the complete output. Advance the saved document state only after a successful write. Keep explicit confirmation for unsaved changes and file overwrites.
- Use safe Rust for application code and isolate any required native FFI in the platform module. Keep document logic independently testable, and add targeted regression tests for changes to file handling, editing, and tab lifecycle.
- Keep appearance colors in semantic tokens and preferences in the per-user app configuration file. Applying preferences must preserve open document content, selections, and history.
- Use bounded, interruptible transitions that request frames only while active. Keep the single Animations toggle independent of system appearance.
- Keep the Settings footer absent unless the project owner requests it. Show the version and primary slogan under Help → About. Keep the retired product tagline out of the UI.
- Keep Windows file associations on the stable installer roadmap. Respect Windows default-app choice and keep portable builds free of automatic association registration.
- Before submitting changes, run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, and `cargo build --release --locked`. Use Windows CI and the Windows smoke checklist for changes to the GUI or distribution.
- Commit `Cargo.lock` with dependency changes. Review compatibility, features, and license terms. Refresh the Windows third-party notices when the shipped dependency graph changes.
- Keep editor selection independent of document revision, history, and search matching. Keep scroll positions in the native editor buffer and limit decorations to visible layout. Review local Iced changes against their upstream versions when upgrading.
- Keep session recovery opt-in and local. Save only dirty text and its required save baseline. Serialize writes under the process lock, and retain unresolved data for manual recovery. Keep explicit tab close and original-file saves subject to the existing confirmations.
- Keep performance claims tied to measured builds and test environments. Product licensing, release publication, and merging require the project owner's approval.

## mono. identity

| Role | Text |
| --- | --- |
| Brand | mono. |
| Primary slogan | Small apps. No bloat. |
| Secondary slogan | Designed to be different. |

### Official manifesto

Software should feel invisible.

Fast to open. Easy to use. Hard to replace.

- No unnecessary features.
- No forced accounts.
- No ads. No tracking.
- No telemetry.
- Your data stays yours.
- Your computer. Your control.

### Privacy

Operate locally. Do not add telemetry, automatic crash reporting, analytics, tracking, unnecessary network requests, or remote assets.
