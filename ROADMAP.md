# Roadmap

What Keelmark does today, and what's next. Order can change when a real rejection shows something more urgent. [Share yours](../../issues/new?template=rejection.yml) and it may move up the list.

## Today (0.5)

- Reads your project: Expo (the final config, after config plugins), React Native, Flutter, KMP, Swift and Kotlin.
- Reads the build you're about to upload: `.ipa` and `.aab`.
- Seven rules: missing, changed, generic and empty purpose strings, undeclared privacy reasons, the Android target API level, and permissions that need a Play Console declaration. See the [README](README.md#what-it-checks-today).
- `keelmark diff` between two builds, and `keelmark explain` for every rule.
- `--json` output, exit codes for CI, a read-only MCP server, and a Claude Desktop bundle.

## Next

- **CI.** A GitHub Action, with Markdown and SARIF output, so findings show up on pull requests.
- **A report you can share.** One local HTML file.
- **Store listing reader.** Read your live App Store listing (no keys needed), so Keelmark can compare the build with what the store shows.
- **More rules from real rejections.**
- **Guides.** One page per common rejection, each ending with the rule that catches it.

## Later

- **Store data with your own read-only keys.** App Store Connect and Google Play: privacy labels, prices and the last approved build.

## Pro

Pro adds memory across releases: release history, the evidence ledger, regression memory and a Mac app. See [pricing](https://keelmark.dev/#pricing). Everything in "Today" and "Next" stays free.

## Not planned

- An account, a server, or anything that uploads your code.
- Telemetry.
- An MCP tool that writes to your code, project or store data.
