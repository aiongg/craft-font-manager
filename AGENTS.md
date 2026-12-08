# AGENTS.md: guide for AI agents and contributors

Craft Font Manager is the **Craft App Suite**'s font app. It lists the fonts the suite's apps see
(the system's and the suite's font store), and installs and removes fonts from the Google Fonts
and Noto collections in the font store. It is written in **Rust only**: a native app on the
craft-libs framework (egui). **No Tauri, Electron or webview shells**, ever.

The product name is **Craft Font Manager** in user-facing text. Machine names stay lowercase: the
binary `craft-font-manager`, the app id `ai.storyteller.craft-font-manager`, and the settings
folder `craft-font-manager`.

Shared code lives in [craft-libs](https://github.com/storytold/craft-libs). Its
`docs/craft-framework.md` (sections 2.2 and 3.5) describes how an app hosts the framework.

## 1. What lives where

The font browser is craft-libs' `craft-font-manager` crate: search and filters over the font
indexes, installed fonts by family, the `Installer` interface with craft-font-store's store, and
`FontsPanel`, the browser as one panel. ArtCraft Launcher shows the same panel. Changes to the
panel, its strings, the download consent or its tests go to craft-libs (`crates/font-manager`).

This repository is the app:

```text
apps/craft-font-manager    package craft-font-manager-app, binary craft-font-manager
  build.rs                 craft-i18n catalogs (CRAFT_I18N_DIR) and craft-fonts interface faces
                           (CRAFT_FONTS_DIR), both optional
  src/main.rs              --version, the window spec and placement, craft-ui's app runner
  src/app.rs               FontManager (ShellApp): the Host, settings, appearance, and the AppShell
                           over the Views
  src/fonts.rs             FontsView: FontsPanel over the font catalog and the suite's font store
  src/look.rs              SuiteLook: the suite's theme selection as the runtime's root values
  src/prefs.rs             Prefs: config.toml through craft-settings; library sections live beside it
  src/words.rs             the I18n: craft-i18n's rows joined with the panel's own
```

Every library feature reads its services from the `Host` the app passes in each frame's
`FrameInput`: the language, settings sections (`fonts_panel` for the panel) and the job service.

Where new features go:

- A new view (the user's font folders, collections) is a field of `Views` with its own module,
  shown by the `AppShell` in `app.rs`. A sidebar is a `start` slot of that shell.
- The app's own settings are fields of `Prefs`; each top-level field is a section of `config.toml`.
- Strings go in the app's craft-i18n catalog, `craft-font-manager.tsv`; English is the source.

## 2. Golden rules

- **Non-test code never panics.** No `unwrap()`, `expect()`, `panic!`, `unreachable!`, `todo!` or
  `unimplemented!`. Every crate root carries
  `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]`.
- **No `unsafe`.** The workspace sets `unsafe_code = "forbid"`.
- **Nothing is downloaded at startup**, and downloads need the user's consent. The panel and
  craft-font-store enforce this; the app adds no network use of its own and names no preview
  service.
- **A missing translation never fails the build**: the word shows in English.
- **One craft-libs revision.** Every craft-libs dependency and patch in `Cargo.toml` names the
  same `rev`. `[patch.crates-io]` copies craft-libs' patches at that revision (its vendored crates,
  and the egui and winit forks `craft::egui_fork` names); move them together. A test checks
  `Cargo.lock` against the forks.
- **Assets need attribution.** Every bundled asset gets a row in `ATTRIBUTION.md` in the same
  change.
- Comments say only what the code can't: why, constraints, invariants.

## 3. Before you finish a task

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
