<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/logo/keelmark-mark-dark.svg">
    <img src="docs/logo/keelmark-mark.svg" width="64" height="64" alt="Keelmark">
  </picture>
</p>

<h1 align="center">Keelmark</h1>

<p align="center"><strong>Know what changed before App Review does.</strong><br>
A local CLI and MCP server that catches App Store and Google Play rejection risks before you submit.</p>

<p align="center">
  <a href="../../releases/latest"><img src="https://img.shields.io/github/v/release/DustinDoan315/keelmark-cli?label=release&color=0a7cff" alt="Latest release"></a>
  <a href="../../releases"><img src="https://img.shields.io/github/downloads/DustinDoan315/keelmark-cli/total?label=downloads" alt="Downloads"></a>
  <a href="../../stargazers"><img src="https://img.shields.io/github/stars/DustinDoan315/keelmark-cli?style=flat&label=stars" alt="GitHub stars"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="MIT licence"></a>
  <a href="../../actions/workflows/ci.yml"><img src="https://github.com/DustinDoan315/keelmark-cli/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="../../discussions"><img src="https://img.shields.io/github/discussions/DustinDoan315/keelmark-cli?label=discussions" alt="Discussions"></a>
  <a href="../../commits/main"><img src="https://img.shields.io/github/last-commit/DustinDoan315/keelmark-cli?label=last%20commit" alt="Last commit"></a>
</p>

<p align="center">
  <a href="https://registry.modelcontextprotocol.io/"><img src="https://img.shields.io/badge/MCP_Registry-io.github.DustinDoan315%2Fkeelmark-blue" alt="Listed in the MCP Registry"></a>
  <a href="#get-started"><img src="https://img.shields.io/badge/brew-dustindoan315%2Fkeelmark-FBB040?logo=homebrew&logoColor=white" alt="Homebrew tap"></a>
  <a href="#use-it-with-ai-agents"><img src="https://img.shields.io/badge/Claude_Desktop-.mcpb-D97757" alt="Claude Desktop bundle"></a>
  <img src="https://img.shields.io/badge/platforms-macOS%20%7C%20Linux%20%7C%20Windows-lightgrey" alt="macOS, Linux, Windows">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Expo-000020?logo=expo&logoColor=white" alt="Expo">
  <img src="https://img.shields.io/badge/React_Native-20232A?logo=react&logoColor=61DAFB" alt="React Native">
  <img src="https://img.shields.io/badge/Flutter-02569B?logo=flutter&logoColor=white" alt="Flutter">
  <img src="https://img.shields.io/badge/Swift-F05138?logo=swift&logoColor=white" alt="Swift">
  <img src="https://img.shields.io/badge/Kotlin-7F52FF?logo=kotlin&logoColor=white" alt="Kotlin">
</p>

<p align="center"><a href="https://keelmark.dev">keelmark.dev</a> · <a href="#get-started">Get started</a> · <a href="#use-it-in-ci">CI</a> · <a href="#use-it-with-ai-agents">MCP server</a> · <a href="#what-it-checks-today">Rules</a></p>

<p align="center"><img src="docs/keelmark-check.gif" width="820" alt="keelmark check on an Expo app: build 82 has a different photo purpose string than the project, plus two Play declaration warnings"></p>

Keelmark is a release check for iOS App Store and Google Play apps. It compares the build you're about to submit with your last approved one (permission strings, prices, screenshots, privacy labels) and checks every promise in your listing against proof from the build.

It runs on your machine. No account, no upload, no telemetry.

It catches things like an Expo config plugin overwriting your `NSPhotoLibraryUsageDescription`, a generic purpose string ("Allow $(PRODUCT_NAME) to access your camera") that gets you a Guideline 5.1.1 rejection, or a library that quietly adds `READ_MEDIA_IMAGES` and needs a Play Console declaration.

> **Status: pre-alpha.** `keelmark check` reads your project folder (Expo, React Native, Flutter, Swift, Kotlin) and the `.ipa`/`.aab` you're about to upload, and checks purpose strings and Android permissions. Reading store data is next. The free CLI and MCP server are open source (MIT) in this repo, along with releases, the changelog and issues.

## Get started

Three steps. No account, no config file, no keys:

```bash
curl -fsSL https://keelmark.dev/install.sh | sh      # 1. install (or: brew install dustindoan315/keelmark/keelmark)
cd your-app                                          # 2. your Expo, React Native, Flutter, Swift or Kotlin app
keelmark check                                       # 3. check it
```

On Windows, install with `irm https://keelmark.dev/install.ps1 | iex` in PowerShell.

No app at hand? `keelmark check --demo` runs on a built-in sample:

```
Demo: a sample app, Glimpsed 1.4, with a planted problem.

BLOCKER [ios · submitted-build] Build 82 has a different NSPhotoLibraryUsageDescription than your project
  closes when: A new build reaches the store with the project text
BLOCKER [ios · submitted-build] NSPhotoLibraryUsageDescription names the permission, not the purpose
  closes when: The purpose string says what the app does with the data
Not ready · 2 blockers · 0 warnings · 3 rules run, 0 not run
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

macOS builds from 0.1.1 on are signed with a Developer ID and notarized by Apple, so they open normally after a browser download.
</details>

## Use it in CI

`keelmark check` exits `1` when a blocker is open, so it can stop a release job before you upload. In GitHub Actions:

```yaml
# .github/workflows/release-check.yml
name: Release check
on: [pull_request]
jobs:
  keelmark:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Install Keelmark
        run: |
          curl -fsSL https://keelmark.dev/install.sh | KEELMARK_NO_MODIFY_PATH=1 sh
          echo "$HOME/.keelmark/bin" >> "$GITHUB_PATH"
      - name: Check the release
        run: keelmark check --ci
```

Add `--json` to get machine-readable findings, or `--ipa` / `--aab` to check a specific build. Pin a version with `KEELMARK_VERSION=0.3.1`.

## Use it with AI agents

A read-only MCP server ships in the same binary. It can read your findings but can never change store data, your code or your project:

```bash
claude mcp add keelmark -- keelmark mcp     # Claude Code
codex mcp add keelmark -- keelmark mcp      # OpenAI Codex CLI
```

**Cursor, Windsurf and other MCP clients:** add this to your MCP config (for Cursor, `.cursor/mcp.json`):

```json
{
  "mcpServers": {
    "keelmark": { "command": "keelmark", "args": ["mcp"] }
  }
}
```

Then ask your agent something like *"Run keelmark on this app and fix any blockers before I submit."* The `run_check` tool returns the findings; your agent makes the fix, Keelmark checks it again.

**Claude Desktop (macOS):** download [`keelmark.mcpb`](../../releases/latest/download/keelmark.mcpb) and double-click it. Nothing else to install. Keelmark is also listed in the [MCP Registry](https://registry.modelcontextprotocol.io/) as `io.github.DustinDoan315/keelmark`.

Rated by independent MCP directories:

[![M8ven Score](https://m8ven.ai/badge/mcp/dustindoan315-keelmark-cli-ydcsau?v=3d02b7bbd8e27f469025f971bee27d43)](https://m8ven.ai/mcp/dustindoan315-keelmark-cli-ydcsau?s=readme)

[![Keelmark MCP server](https://mcprush.com/badge/keelmark-mcp/card.svg)](https://mcprush.com/to/keelmark-mcp?ref=badge)

## What it checks today

| Rule | Store | What it flags | Severity |
| --- | --- | --- | --- |
| **AP-031** | App Store | A purpose string in the build differs from your project (e.g. an Expo config plugin overwrote it) | Blocker |
| **AP-R03** | App Store | A generic purpose string that names the permission, not the purpose (Guideline 5.1.1) | Blocker |
| **AP-030** | App Store | An empty purpose string | Blocker |
| **AN-012** | Google Play | A permission that needs a Play Console declaration, such as `READ_MEDIA_IMAGES` | Warning |

It reads your project (Expo's final config after config plugins, React Native, Flutter, KMP, Swift, Kotlin) and the `.ipa` / `.aab` you're about to upload, including every translated purpose string. Next up: privacy manifests (ITMS-91053), Android target API level and store listing checks. See the [roadmap](ROADMAP.md).

## Build from source

You need Node 22.13+ and pnpm 9. The Swift helper (macOS only) needs Xcode 16.

```sh
git clone https://github.com/DustinDoan315/keelmark-cli
cd keelmark-cli
pnpm install
pnpm check   # lint, build and test
node packages/cli/dist/index.js check --project path/to/your/app
```

The code lives in `packages/`: `core` (the rules and project readers), `cli`, `mcp` (the MCP server) and `licence`. Pull requests are welcome; see [CONTRIBUTING](CONTRIBUTING.md).

## FAQ

**How is this different from fastlane `precheck`?**
`precheck` lints the metadata you're about to submit against a fixed list. Keelmark remembers: it compares the build you're shipping with the last one Apple or Google approved, and with what the store listing currently says. Most surprises come from something that changed, not from a bad string in isolation.

**Does it upload my code or keys?**
No. It reads your project folder and, if you add them, read-only App Store Connect and Google Play keys, and talks only to Apple, Google and Expo with your own credentials. No account, no server, no telemetry. See the [privacy page](https://keelmark.dev/privacy).

**Can it guarantee approval?**
No. It reports what it can prove. A check that can't run because a source is missing is listed as "not run", never counted as passed.

**Is it free?**
The CLI and the MCP server are free. Pro adds release history, the evidence ledger, regression memory and the Mac app; see [pricing](https://keelmark.dev/#pricing). The CLI and MCP server source is in this repo under the MIT licence.

**Which stacks?**
Expo, React Native, Flutter and KMP (iOS + Android), Swift (iOS), Kotlin (Android).

## Help shape the rules

Keelmark's rules come from real rejections. If App Review or Google Play rejected you, [share it](../../issues/new?template=rejection.yml). Nothing needs to be private: the guideline number and what changed is enough.

- [Report a bug](../../issues/new?template=bug.yml) · [Suggest a rule](../../issues/new?template=rule-idea.yml)
- Questions and ideas: [Discussions](../../discussions)
- [Roadmap](ROADMAP.md) · [Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Changelog](CHANGELOG.md)
- Security issues: see [SECURITY.md](SECURITY.md)

If Keelmark saved you a rejection, a ⭐ on this repo helps other app developers find it.
