# Contributing

Thanks for helping. Keelmark's rules come from real rejections, so the most useful thing you can send is what actually happened to your app.

## Share a rejection

App Review or Google Play rejected you? [Open a rejection report](../../issues/new?template=rejection.yml). Nothing needs to be private: the guideline number, the key sentence from the rejection, and what changed since your last approved release are enough. Remove app names and anything else you'd rather not share.

If it's a pattern Keelmark can check from a project or build, it becomes a rule. The rule's ID ends in `R` (like AP-R03), and the changelog credits the report unless you'd rather it didn't.

## Report a false alarm or a miss

Both are bugs. [Open a bug report](../../issues/new?template=bug.yml) with:

- the `keelmark --version`,
- your stack (Expo, React Native, Flutter, Swift, Kotlin),
- the finding, or what it should have found,
- ideally the output of `keelmark check --json` with private values removed.

## Install problems

If `install.sh`, `install.ps1` or Homebrew didn't work on the first try, please report it, even if you found a workaround. Getting started without help is the most important thing to get right.

## Suggest a rule

Know a check Keelmark should run? [Suggest a rule](../../issues/new?template=rule-idea.yml). Say what it should catch and where the proof lives (project, build or store listing).

## Questions and ideas

Use [Discussions](../../discussions) for questions, ideas and showing what Keelmark found in your app. Issues are for bugs and rejection reports.

## Code

The free CLI and MCP server are open source under the MIT licence, and pull requests are welcome. Rules live in `native/src/engine.rs`, and their wording in `native/src/rules.rs`. Before you open one, run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test --locked` in `native/`. Every rule needs a test that fails and one that passes. For a new rule, open a "Suggest a rule" issue first so we can agree on what it should catch. Small fixes can go straight to a pull request.

## Code of conduct

Be kind; see the [code of conduct](CODE_OF_CONDUCT.md).

## Security

Please don't open a public issue for a security problem. See [SECURITY.md](SECURITY.md).
