# Building and packaging

Rust 1.85 or newer. GTK 4.14 or newer (4.18 on macOS). SQLite is bundled.

Only Linux has been built and run by the author of this code. The macOS and
Windows steps below, and their CI jobs, have not been run yet.

## Debian, Kali, Ubuntu

    sudo apt install libgtk-4-dev build-essential dpkg-dev adwaita-icon-theme
    MAINTAINER="Your Name <you@example.com>" ./packaging/linux/build-deb.sh
    sudo apt install ./dist/handlescout_*.deb

A package needs at least the C library and GTK versions of the machine that
built it, so build on the oldest distribution you want to support.

Credentials are stored through the Secret Service (gnome-keyring or KWallet).
Without one they last until the app closes.

## macOS

    brew install gtk4 pkgconf adwaita-icon-theme
    cargo build --release -p handlescout-app

The result needs Homebrew's GTK. A distributable `.app` must also bundle the
GTK libraries, icons and schemas, then be signed and notarized. Not provided.
Credentials use the Keychain. Window buttons are the native ones.

## Windows (MSYS2, UCRT64 shell)

    pacman -S mingw-w64-ucrt-x86_64-{rust,gtk4,adwaita-icon-theme,pkgconf,gcc}
    cargo build --release -p handlescout-app

Running outside MSYS2 requires shipping the GTK DLLs, icons and schemas next
to the executable, usually with an installer. Not provided. The program opens
a console window, which also carries the command-line output. Credentials use
Credential Manager. Snap Layouts on the maximize button is not supported.

## Before publishing

Choose a license and add it to the repository and the package. Run a
dependency audit, for example with `cargo audit`.
