#!/usr/bin/env sh
# install.sh — downloads the latest rsc-boundary release binary for your OS/architecture
# from GitHub Releases and installs it to ~/.local/bin (or $INSTALL_DIR if set).
#
# Usage:
#   curl --proto '=https' --tlsv1.2 -sSf https://raw.githubusercontent.com/lifeofcapo/rsc-boundary/main/install.sh | sh
#
# This only works once a tagged release exists (see README.md "Releasing a new version") —
# it downloads a pre-built archive from the repo's GitHub Releases page, it does not compile
# anything, so no Rust installation is required to use it.

set -eu

REPO="lifeofcapo/rsc-boundary"
BIN_NAME="rsc-boundary"
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"

say() {
    printf 'rsc-boundary install: %s\n' "$1"
}

fail() {
    printf 'rsc-boundary install: error: %s\n' "$1" >&2
    exit 1
}

# --- detect OS and architecture, map to the target triple used by release.yml -------------

os="$(uname -s)"
arch="$(uname -m)"

case "$os" in
    Linux)
        case "$arch" in
            x86_64 | amd64) target="x86_64-unknown-linux-gnu" ;;
            aarch64 | arm64) target="aarch64-unknown-linux-gnu" ;;
            *) fail "unsupported Linux architecture: $arch" ;;
        esac
        archive_ext="tar.gz"
        ;;
    Darwin)
        case "$arch" in
            x86_64) target="x86_64-apple-darwin" ;;
            arm64) target="aarch64-apple-darwin" ;;
            *) fail "unsupported macOS architecture: $arch" ;;
        esac
        archive_ext="tar.gz"
        ;;
    *)
        fail "unsupported OS: $os (on Windows, download the .zip manually from https://github.com/$REPO/releases/latest, or use WSL to run this script)"
        ;;
esac

# --- find the latest release tag via the GitHub API ----------------------------------------

say "detecting latest release..."
latest_tag="$(curl --proto '=https' --tlsv1.2 -sSf "https://api.github.com/repos/$REPO/releases/latest" \
    | grep '"tag_name":' | head -n1 | sed -E 's/.*"tag_name": *"([^"]+)".*/\1/')"

if [ -z "$latest_tag" ]; then
    fail "could not determine the latest release tag. Check https://github.com/$REPO/releases"
fi

archive_name="${BIN_NAME}-${latest_tag}-${target}.${archive_ext}"
download_url="https://github.com/$REPO/releases/download/${latest_tag}/${archive_name}"

say "downloading $archive_name ..."
tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

if ! curl --proto '=https' --tlsv1.2 -sSfL "$download_url" -o "$tmp_dir/$archive_name"; then
    fail "download failed: $download_url
Check that a release exists for your platform at https://github.com/$REPO/releases/latest"
fi

say "extracting..."
tar -xzf "$tmp_dir/$archive_name" -C "$tmp_dir"

mkdir -p "$INSTALL_DIR"
mv "$tmp_dir/$BIN_NAME" "$INSTALL_DIR/$BIN_NAME"
chmod +x "$INSTALL_DIR/$BIN_NAME"

say "installed to $INSTALL_DIR/$BIN_NAME"

case ":$PATH:" in
    *":$INSTALL_DIR:"*)
        say "run it with: $BIN_NAME --help"
        ;;
    *)
        say "note: $INSTALL_DIR is not on your PATH yet. Add this to your shell profile (~/.bashrc, ~/.zshrc, etc.):"
        say "  export PATH=\"$INSTALL_DIR:\$PATH\""
        say "then restart your shell, or run: export PATH=\"$INSTALL_DIR:\$PATH\""
        ;;
esac
