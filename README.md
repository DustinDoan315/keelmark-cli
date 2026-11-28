<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/logo/keelmark-mark-dark.svg">
    <img src="docs/logo/keelmark-mark.svg" width="64" height="64" alt="Keelmark">
  </picture>
</p>

<h1 align="center">Keelmark</h1>

<p align="center"><strong>Know what changed before App Review does.</strong></p>

<p align="center"><a href="https://keelmark.dev">keelmark.dev</a></p>

Keelmark is a release check for App Store and Google Play apps. It compares the build you're about to submit with your last approved one (permission strings, prices, screenshots, privacy labels) and checks every promise in your listing against proof from the build.

It runs on your machine. No account, no upload, no telemetry.

> **Status: pre-alpha.** The engine, the first rules, the CLI and a read-only MCP server work. Project, store and build readers are being built. This repo is where releases, the changelog and issues live.

## Try it in 30 seconds

You don't need an app, a project or any keys:

```bash
curl -fsSL https://keelmark.dev/install.sh | sh      # macOS, Linux
irm https://keelmark.dev/install.ps1 | iex           # Windows PowerShell

keelmark check --demo
```

```
Demo: a sample app, Glimpsed 1.4, with a planted problem.

BLOCKER [ios · submitted-build] Build 82 has a different NSPhotoLibraryUsageDescription than your project
  closes when: A new build reaches the store with the project text
BLOCKER [ios · submitted-build] NSPhotoLibraryUsageDescription names the permission, not the purpose
  closes when: The purpose string says what the app does with the data
Not ready · 2 blockers · 0 warnings · 2 rules run, 0 not run
```

That is a real rejection pattern: the project says one thing, but the build that shipped says another (Expo's default text). Keelmark catches it before App Review does.

Exit codes: `0` ready, `1` a blocker is open, `2` the run itself failed. Use it to gate CI.

The installer picks the right file, checks it against `SHA256SUMS` and installs to `~/.keelmark/bin`.

<details>
<summary>Downloading by hand from Releases instead</summary>

| Your machine | File |
| --- | --- |
| Mac with Apple silicon (M1–M4) | `keelmark-darwin-arm64.tar.gz` |
| Intel Mac | `keelmark-darwin-x64.tar.gz` |
| Linux x64 / arm64 | `keelmark-linux-x64.tar.gz` / `keelmark-linux-arm64.tar.gz` |
| Windows | `keelmark-windows-x64.zip` |

On macOS, 0.1.0 isn't notarized yet, so a file downloaded in a browser is blocked ("Apple could not verify…"). After extracting, run `xattr -d com.apple.quarantine keelmark`, or use the install script above, which doesn't hit this. Notarized builds are coming in 0.1.1.
</details>

## Use it with AI agents

A read-only MCP server ships in the same binary. It can read your findings but can never change store data, your code or your project:

```bash
claude mcp add keelmark -- keelmark mcp     # Claude Code; also works with Cursor and Codex
```

## FAQ

**How is this different from fastlane `precheck`?**
`precheck` lints the metadata you're about to submit against a fixed list. Keelmark remembers: it compares the build you're shipping with the last one Apple or Google approved, and with what the store listing currently says. Most surprises come from something that changed, not from a bad string in isolation.

**Does it upload my code or keys?**
No. It reads your project folder and, if you add them, read-only App Store Connect and Google Play keys, and talks only to Apple, Google and Expo with your own credentials. No account, no server, no telemetry. See the [privacy page](https://keelmark.dev/privacy).

**Can it guarantee approval?**
No. It reports what it can prove. A check that can't run because a source is missing is listed as "not run", never counted as passed.

**Is it free?**
The CLI and the MCP server are free. Pro adds release history, the evidence ledger, regression memory and the Mac app; see [pricing](https://keelmark.dev/#pricing). Source: the free CLI's source will be published here under the MIT licence; for now this repo carries releases and issues.

**Which stacks?**
Expo, React Native, Flutter and KMP (iOS + Android), Swift (iOS), Kotlin (Android).

## Help shape the rules

Keelmark's rules come from real rejections. If App Review or Google Play rejected you, [share it](../../issues/new?template=rejection.yml). Nothing needs to be private: the guideline number and what changed is enough.

- [Report a bug](../../issues/new?template=bug.yml)
- [Changelog](CHANGELOG.md)
- Security issues: see [SECURITY.md](SECURITY.md)
