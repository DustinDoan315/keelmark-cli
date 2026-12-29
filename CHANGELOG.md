# Changelog

Release notes for the `keelmark` CLI. Newest first.

## 0.5.0

- **No more false "Ready".** Before, Keelmark could say "Ready" about an app it had only partly read. Now it says "partial check" and lists what was missing. "Ready" needs your project and a build for every store. Exit codes are unchanged; `--json` has a new `verdict` field.
- **AP-032 (new):** your code asks for the camera, microphone, location, photos, contacts, speech or tracking, but the purpose string is missing. Shows the file and line.
- **AN-013 (new):** the app targets an Android API level below what Google Play accepts (36 for phones).
- **AP-040 (new, warning):** your code uses a required-reason API that your privacy manifest doesn't declare.
- **A clearer report:** grouped by store, with colour, rule IDs, both texts side by side, the reason, the fix, and a snippet to paste into `Info.plist` or `app.json`. `--ci`, `NO_COLOR` and piped output have no colour.
- **`keelmark explain <rule>`** says what a rule means, with a good and a bad example and the official page.
- **`keelmark diff <old> <new>`** shows what changed between two `.ipa` or two `.aab` files.
- **Fixed:** `Info.plist` files with other names, such as `MyApp-Info.plist`, were ignored. Their names now come from the Xcode project.
- **Fixed:** AP-031 no longer flags a build that matches another target's or flavour's text.
- **AP-R03** also flags purpose strings still marked `TODO`.
- **Source:** this repo now holds the Rust source that the releases are built from. 0.4.0 shipped as Rust while the repo still had the older TypeScript version.

## 0.4.0

- **Much smaller downloads.** Keelmark is now a single native executable, with no Node or Bun runtime inside. Each platform download is 1.1–1.4 MiB instead of 39–52 MiB, and the Claude Desktop bundle (`keelmark.mcpb`) is 2.5 MiB instead of 81 MiB. Commands, exit codes, `--json` output and the MCP `run_check` tool work as before.
- **Builds you name are checked strictly.** A file passed with `--ipa` or `--aab` that can't be read, or that belongs to another app, now stops the run with exit code `2`. Before, it became a note and the project-only checks could still report "Ready". Builds Keelmark finds on its own are still skipped when they belong to another app.
- **AP-031** no longer flags a purpose string whose only difference is an Xcode build setting, like `$(PRODUCT_NAME)`, that the build filled in. Any other change to the text is still flagged.
- **Expo:** when the project has a committed native `ios/` or `android/` folder, its bundle ID or package takes precedence over the Expo config.
- **Android:** `AndroidManifest.xml` is now read as XML, so namespaces, entities, single-quoted attributes and `tools:node="remove"` are handled correctly. A manifest that isn't valid XML stops the run with exit code `2` and says which file.

## 0.3.1

- **Claude Desktop:** a one-click MCP Bundle, `keelmark.mcpb` (macOS, Apple silicon and Intel). Download it from the release and double-click. It's also listed in the official MCP Registry as `io.github.DustinDoan315/keelmark`.
- Install with Homebrew: `brew install dustindoan315/keelmark/keelmark` (macOS and Linux). The tap updates automatically with each release.

## 0.3.0

- `keelmark check` now also reads your **build**: the newest `.ipa` and `.aab` in the project folder (root, `build/`, Gradle's `outputs/bundle/release`), or the files you pass with `--ipa` / `--aab`. `--no-builds` checks the project only.
  - `.ipa`: the app's Info.plist and translated purpose strings (Xcode's binary format), plus Expo's runtime version and embedded update ID.
  - `.aab`: the merged AndroidManifest, so permissions that libraries add at build time are checked too.
  - A build with a different bundle ID or package than the project is skipped, never compared.
- **AP-031** now runs on real builds: it flags a purpose string in the build that differs from your project, for example when an Expo config plugin overwrote your text.
- **AN-012** runs on the `.aab`, so a library that adds `READ_MEDIA_VIDEO` or similar is caught.
- The MCP server's `run_check` reads the newest builds in the project too.

## 0.2.0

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
