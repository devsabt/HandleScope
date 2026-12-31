# Handlescout

Status: Phase 5 in progress. All seven phases are in place. See docs/BUILDING.md to package it.
Providers are tested against mock servers, not the live services.

## Build

The window needs GTK 4.14 or newer (4.18 on macOS):

    sudo apt install libgtk-4-dev build-essential adwaita-icon-theme   # Debian, Kali, Ubuntu

Without GTK, build the command line alone with `--no-default-features`.
Running with no arguments opens the window.

Needs Rust 1.85 or newer. 

    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo fmt --all --check
    cargo run -p handlescout-app -- devsabt
    cargo run -p handlescout-app -- bulk names.txt
    cargo run -p handlescout-app -- sessions
    cargo run -p handlescout-app -- resume <session>
    cargo run -p handlescout-app -- retry <session>
    cargo run -p handlescout-app -- export <session> results.csv

Optional credentials, read from the environment:

    HANDLESCOUT_GITHUB_TOKEN     raises the GitHub rate limit
    HANDLESCOUT_X_TOKEN          X API bearer token (paid per use)
    HANDLESCOUT_YOUTUBE_KEY      YouTube Data API key
    HANDLESCOUT_INSTAGRAM_TOKEN and HANDLESCOUT_INSTAGRAM_ACCOUNT_ID

Settings are read from `config.toml` in the per-user config directory
(`~/.config/handlescout/` on Linux). A missing file means defaults.
Set `RUST_LOG=debug` for more logging.
