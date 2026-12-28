# Contributing

All communication happens on GitHub Issues/PRs; don't email maintainers.

Search existing issues before reporting a bug, and use the bug report form.
Keep pull requests focused, explain what changed, and describe how you tested it.
Discuss major architectural or gameplay changes in an issue first. Follow the
conventions in [the development guide](docs/DEVELOPMENT.md).

All participation is covered by the [Code of Conduct](CODE_OF_CONDUCT.md).
Report security issues privately as described in [SECURITY.md](SECURITY.md).

## Build and check

Install stable Rust (1.95 or newer). On Linux, install the ALSA and udev
development headers listed in the [build guide](docs/PLAYING.md#build-from-source).

```sh
git clone https://github.com/isaiahboland-dotcom/C2RS-Hunter-Engine.git c2rs
cd c2rs/pc-ver
cargo build --locked --release
cargo run --locked --release -p c2-launcher --bin c2-launcher
```

Multiplayer: the multiplayer library (`hnet`) is in a private repository. A public source build compiles
against the in-repo stubs in `pc-ver/crates/hnet-stubs/`, so a clone builds and tests without access. In that build,
sessions report "multiplayer unavailable in public source build", and the tests that need the real library are
skipped. Official releases include the full multiplayer library, and only those builds run multiplayer end to end.
With repository access, build against the real library as described in `pc-ver/crates/hnet-stubs/README.md`.

Before submitting Rust changes, run formatting, Clippy and the tests from `pc-ver/`:

```sh
cargo fmt --all
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-features
```

Dependencies are checked for licences, yanked versions and security advisories
with cargo-deny; the policy is in `pc-ver/deny.toml`. To run it locally, install
cargo-deny 0.20.2 (`cargo install cargo-deny --version 0.20.2 --locked`) and run
`cargo deny --locked check advisories licenses bans sources` from `pc-ver/`.
CI checks the other workspaces' lockfiles the same way; the comment at the top of
`pc-ver/deny.toml` shows the options to add.

Links between the Markdown files are checked by `python3 tools/test_doc_links.py`;
a new guide under `docs/` also goes into the [documentation index](docs/README.md).

## Releases

Release steps, versioning and bundle validation are in
[docs/RELEASING.md](docs/RELEASING.md).

## Gameplay regression scenarios

Unit tests do not show whether a change altered how the game plays. For any
change to gameplay, AI, rendering, file loading or performance, including
AI-assisted fixes and optimizations, run the regression scenario before and
after the change and compare the two, as described in
[Validating a change](docs/REGRESSION.md#validating-a-change). An optimization
or refactor must leave the checkpoint state hashes unchanged; a bug fix that
changes them must say which ones and why. Include the results in the pull
request.

## Console builds

Console builds need separate toolchains. Follow the [3DS guide](docs/3DS.md)
or the [Wii U build instructions](wiiu-ver/perf-probe/README.md#build-and-install)
for nightly Rust and devkitPro setup. State which hardware or emulator you tested.

## Translation fixes

All non-English translations (`es`, `fr`, `de`, `pt_br`, `id`, `it`, `tl`, `nl`)
were created with the assistance of Gemini and may not be 100% accurate or
natural in every context.

If you spot a bad translation, awkward phrasing, or text that clips off-screen,
open a quick issue using the **Translation Fix** template—no formal format or
PR required. Just keep it clear and concise:

- **Language** (e.g., Spanish / `es`)
- **Current wording** (or where you saw it, and platform if text clips)
- **Suggested correction**

If you prefer to submit a PR directly, edit the relevant file under
`locales/<code>.toml` (see `docs/LOCALIZATION.md`) and run
`cargo test -p c2-core text` from `pc-ver/` to verify placeholders and keys.

## Files you must not share

Do not commit or attach SDK files, SDK binaries, original game assets, mod files,
or the original C++ source to issues or pull requests. Users supply their own
game and mod files; keep generated packs local. Tests must use synthetic fixtures.
Recipes may share credits, download links and hashes, as described in the
[distribution rules](docs/DEVELOPMENT.md#2-legal--distribution-rules-hard-rules).

Contributions are licensed under the project's [MIT license](LICENSE).
