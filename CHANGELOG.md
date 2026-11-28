# Changelog

Release notes for the `keelmark` CLI. Newest first.

## Unreleased (0.2.0)

- `keelmark check` now checks the app in the current folder (or `--project <dir>`): Expo, React Native, Flutter, Swift and Kotlin.
  - Expo: asks the project's own Expo CLI for the final config, so purpose strings and permissions that config plugins add or overwrite are included. Without installed dependencies it reads `app.json` and says the result is partial.
  - iOS: `Info.plist`, `INFOPLIST_KEY_*` build settings in the Xcode project, and translations in `*.lproj/InfoPlist.strings` or Expo `locales`.
  - Android: `AndroidManifest.xml` (respecting `tools:node="remove"`) and Gradle.
- `keelmark init` finds the app, shows what Keelmark can read and saves `.keelmark/app.yaml` (no secrets).
- New rules: **AP-030** an empty purpose string (blocker); **AN-012** a permission that needs a Play Console declaration, such as `READ_MEDIA_IMAGES` (warning).
- **AP-R03** now catches generic strings for calendars, reminders, Bluetooth, motion and more, including Expo plugin defaults like "Allow $(PRODUCT_NAME) to access your calendars".
- Rules for a store your app doesn't ship to are left out of the report.
- The MCP server's `run_check` takes a `projectDir`.

## 0.1.1

- macOS binaries are now signed with a Developer ID and notarized by Apple, so a file downloaded in a browser opens without the "Apple could not verify…" warning.
- The install script adds Keelmark to your PATH (zsh, bash or fish) and says where. Set `KEELMARK_NO_MODIFY_PATH=1` to skip that.

## 0.1.0 — preview

The first public build. It shows how Keelmark works; it doesn't read your own project yet.

- `keelmark check --demo` runs the checks on a built-in sample app (Glimpsed 1.4) whose shipped build has a different permission string than its project. Two blockers, exit code 1.
- `keelmark check --snapshots <file>` checks snapshots you provide as JSON (see `examples/`).
- `keelmark mcp` starts the read-only MCP server for Claude Code, Cursor and Codex.
- `keelmark licence activate <key>` and `keelmark licence status` for founding Pro licences, checked offline.
- Exit codes: `0` ready, `1` a blocker is open, `2` the run failed.
- Binaries for macOS (Apple silicon and Intel), Linux (x64 and arm64) and Windows (x64). The installer checks `SHA256SUMS` before installing.

Next, in 0.2: `keelmark init` and readers for your Expo, React Native, Swift and Kotlin projects, so `keelmark check` runs on your own app.
