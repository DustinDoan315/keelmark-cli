# Roadmap

What Keelmark does today, and what's next. Order can change when a real rejection shows something more urgent. [Share yours](../../issues/new?template=rejection.yml) and it may move up the list.

## Today (0.3)

- Reads your project: Expo (the final config, after config plugins), React Native, Flutter, KMP, Swift and Kotlin.
- Reads the build you're about to upload: `.ipa` and `.aab`.
- Rules:
  - **AP-031** flags a purpose string in the build that differs from your project.
  - **AP-R03** flags a generic purpose string that names the permission instead of the purpose.
  - **AP-030** flags an empty purpose string.
  - **AN-012** flags an Android permission that needs a Play Console declaration.
- `--json` output, exit codes for CI, a read-only MCP server, and a Claude Desktop bundle.

## Next

- **Store listing reader.** Read your live App Store listing (no keys needed), so Keelmark can compare the build with what the store shows.
- **More rules from real rejections.** First up: privacy manifests (ITMS-91053), Android target API level, and Play photo and video permissions.
- **`keelmark doctor`.** Shows which sources were found, which are missing and why.
- **CI.** SARIF output and a GitHub Action, so findings show up on pull requests.
- **Guides.** One page per common rejection, each ending with the rule that catches it.

## Later

- **Store data with your own read-only keys.** App Store Connect and Google Play: privacy labels, prices and the last approved build.
- **Source on GitHub.** The free CLI's source will be published in this repo under the MIT licence.

## Pro

Pro adds memory across releases: release history, the evidence ledger, regression memory and a Mac app. See [pricing](https://keelmark.dev/#pricing). Everything in "Today" and "Next" stays free.

## Not planned

- An account, a server, or anything that uploads your code.
- Telemetry.
- An MCP tool that writes to your code, project or store data.
