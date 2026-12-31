# Contributing to FrameLab

[Tiếng Việt](../../CONTRIBUTING.md) | **English** | [简体中文](../zh-CN/CONTRIBUTING.md)

## What you need

- 64-bit Windows 10 or 11
- Rust 1.99.1 or later
- Node.js 22.12 or later
- Visual Studio Build Tools with C++

## Build

```
cd src
node app/ui/build.mjs
cargo build --release -p framelab-app
C:\temp_build\framelab\release\framelab-app.exe
```

All build output and `node_modules` go to `C:\temp_build`, not into the repository. Build the interface first, because the application embeds it in the exe file.

## Test

| Command, run in `src` | What it covers |
|---|---|
| `cargo test --workspace` | Engine, TCP, bridges, remote access |
| `cargo test -p framelab-io --test serial -- --ignored` | Virtual COM ports. Needs the usbip-win2 driver |
| `cargo clippy --workspace --all-targets -- -D warnings` | Common mistakes in Rust code |
| `node app/ui/build.mjs --e2e` | The real application, driven through WebView2. Make a release build first |

The self-update test runs separately: `node e2e/update.mjs` in `C:\temp_build\framelab-ui\work`, with the variable `FRAMELAB_SOURCE` pointing to the `src` folder. Build the application again afterwards.

## Conventions

- The engine (`framelab-core`) does no I/O and never reads the clock.
- New libraries must be under MIT, BSD, Apache-2.0 or an equivalent license. Do not copy GPL code.
- Interface text is written in Vietnamese inside `tr("…")`, with English and Chinese translations in `app/ui/src/i18n.ts`. A missing translation fails the build.
- The in-app help is in `app/ui/src/help/`. All three languages must have the same sections, tables and figures. The syntax is described at the top of `Help.tsx`.
- When the interface changes, retake the help pictures: `node e2e/pictures.mjs`, run the same way as the self-update test above.
- Code comments and commit messages are in Vietnamese. English is welcome in issues and pull requests.

## Send a change

1. For a large change, open an issue first to agree on the approach.
2. Keep each pull request to one thing, with a test for what you changed.
3. Add changes that users can see to the Unreleased part of the [changelog](CHANGELOG.md), in all three languages if you can.

Contributions are released under the Apache-2.0 license of the project.

## Release

1. Change the version in `src/Cargo.toml` and `src/app/src-tauri/tauri.conf.json`, then run `cargo update -w`.
2. Describe what is new in `src/release/notes.json` and in the [changelog](CHANGELOG.md).
3. Push the tag `v<version>`. GitHub Actions tests, packages, signs and publishes it.

Updates are signed with the key in the secret `FRAMELAB_SIGNING_KEY`, see [key.mjs](../../src/release/key.mjs). The build never sees this key: [make.mjs](../../src/release/make.mjs) packages, then [sign.mjs](../../src/release/sign.mjs) signs in a separate job. Running the Release workflow by hand on GitHub only builds and publishes nothing.
