# Changelog

Release notes for the `keelmark` CLI. Newest first.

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
