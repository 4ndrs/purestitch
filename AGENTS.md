# PureStitch development

Target macOS and Linux with stable Rust, FFmpeg and optional JavaScript-enabled mpv. Build with `cargo build --locked --release`. Keep the helper directly loadable in mpv.

Use the [domain vocabulary](docs/agents/domain.md), [issue workflow](docs/agents/issue-tracker.md) and [labels](docs/agents/triage-labels.md). Use one implementation issue per feature branch and PR. Sign Conventional Commits with `git agent-commit`. Never push to main. Merge, tag, release and publish only with explicit authorization for each action.

Run the four checks in README.md before submitting. Test through the CLI or mpv binding using synthetic media. Keep private media, paths and diagnostics out of git and GitHub. Include limitations and pending manual checks in PRs.
