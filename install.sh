#!/usr/bin/env bash
# Install tumi. Works from a checkout, or piped from curl:
#   curl -fsSL https://raw.githubusercontent.com/kalshux/tumi/main/install.sh | bash
# Override the repo for a fork: TUMI_REPO=https://github.com/you/tumi.git ... | bash
set -euo pipefail

REPO="${TUMI_REPO:-https://github.com/kalshux/tumi.git}"

if [[ -f "./Cargo.toml" ]] && grep -q '^name = "tumi"' Cargo.toml 2>/dev/null; then
    SRC="$(pwd)"
else
    # Piped from curl: there is no checkout, so fetch the source.
    if ! command -v git >/dev/null 2>&1; then
        echo "tumi: git is needed for the curl install (or clone the repo yourself)" >&2
        exit 1
    fi
    TMP="$(mktemp -d)"
    trap 'rm -rf "$TMP"' EXIT
    echo "fetching $REPO ..."
    git clone --depth 1 "$REPO" "$TMP/tumi" >/dev/null 2>&1 || {
        echo "tumi: could not clone $REPO (set TUMI_REPO to your fork)" >&2
        exit 1
    }
    SRC="$TMP/tumi"
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo "tumi needs Rust to build: https://rustup.rs" >&2
    exit 1
fi

cd "$SRC"
cargo build --release

PREFIX="${TUMI_PREFIX:-$HOME/.local}"
if [[ ${EUID:-$(id -u)} -eq 0 && -z "${TUMI_PREFIX:-}" ]]; then
    PREFIX="/usr/local"
fi

install -d "$PREFIX/bin"
install -m 0755 target/release/tumi "$PREFIX/bin/tumi"
echo "installed tumi to $PREFIX/bin/tumi"

case ":$PATH:" in
    *":$PREFIX/bin:"*) ;;
    *)
        echo
        echo "add this to your shell rc file so tumi is found:"
        echo "  export PATH=\"$PREFIX/bin:\$PATH\""
        ;;
esac
