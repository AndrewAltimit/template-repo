#!/bin/bash
# gh-validator installer
#
# Installs gh-validator to ~/.local/bin/gh, where it shadows the real gh.
# From a checkout it builds from source; otherwise it downloads a release.
#
# Usage:
#   ./install.sh
#
#   curl -sSL https://raw.githubusercontent.com/AndrewAltimit/template-repo/main/tools/rust/gh-validator/install.sh | bash
#
# Or from a specific release tag of the repository:
#   curl -sSL .../install.sh | bash -s -- v1.26.0
#
# For a fork, set GH_VALIDATOR_REPO=your-user/template-repo

set -e

# Configuration
REPO="${GH_VALIDATOR_REPO:-AndrewAltimit/template-repo}"
BINARY_NAME="gh"
INSTALL_DIR="${HOME}/.local/bin"
BUILD_HINT="To build instead: clone the repository, install Rust, and run tools/rust/gh-validator/install.sh"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

info() {
    echo -e "${GREEN}[INFO]${NC} $1"
}

warn() {
    echo -e "${YELLOW}[WARN]${NC} $1"
}

# To stderr: stdout is captured where this runs inside $(...)
error() {
    echo -e "${RED}[ERROR]${NC} $1" >&2
    exit 1
}

# Detect platform
detect_platform() {
    local os
    local arch
    os=$(uname -s | tr '[:upper:]' '[:lower:]')
    arch=$(uname -m)

    case "$os" in
        linux)
            case "$arch" in
                x86_64) echo "gh-linux-x64" ;;
                aarch64|arm64) echo "gh-linux-arm64" ;;
                *) error "Unsupported architecture: $arch" ;;
            esac
            ;;
        darwin)
            case "$arch" in
                x86_64) echo "gh-macos-x64" ;;
                arm64) echo "gh-macos-arm64" ;;
                *) error "Unsupported architecture: $arch" ;;
            esac
            ;;
        mingw*|msys*|cygwin*)
            echo "gh-windows-x64.exe"
            ;;
        *)
            error "Unsupported OS: $os"
            ;;
    esac
}

# Print the crate directory if this script runs from a gh-validator checkout.
# Piped through bash, BASH_SOURCE is empty and "." is an arbitrary directory,
# so the crate name is checked too.
find_checkout() {
    local dir
    dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    if grep -qs '^name = "gh-validator"' "$dir/Cargo.toml"; then
        echo "$dir"
    fi
}

# Whether $1 is a working gh-validator binary (and not, say, an error page)
is_gh_validator() {
    "$1" --wrapper-integrity 2>/dev/null | grep -q '^wrapper=gh-validator$'
}

# Copy the binary $1 to $2
install_binary() {
    rm -f "$2"
    cp "$1" "$2"
    chmod +x "$2"
    info "Installed to: $2"
    finalize_install "$2"
}

# Main installation function
main() {
    local version="${1:-}"
    local install_path="${INSTALL_DIR}/${BINARY_NAME}"
    mkdir -p "$INSTALL_DIR"

    # From a checkout: build, so a stale target/release binary is never
    # installed; without cargo, use an existing binary.
    local checkout
    checkout="$(find_checkout)"
    if [ -n "$checkout" ]; then
        local local_binary="$checkout/target/release/gh"
        if command -v cargo &> /dev/null; then
            info "Building from source..."
            # --target-dir: a CARGO_TARGET_DIR in the environment must not
            # leave an old binary at the path we install from.
            (cd "$checkout" && cargo build --release --target-dir "$checkout/target") \
                || error "Build from source failed"
        elif [ -f "$local_binary" ]; then
            warn "cargo not found; installing existing binary: $local_binary"
        fi
        if [ -f "$local_binary" ]; then
            install_binary "$local_binary" "$install_path"
            return 0
        fi
    fi

    # Otherwise download a release
    info "Detecting platform..."
    local asset_name
    asset_name=$(detect_platform)
    info "Platform: $asset_name"

    # The binaries are assets of the repository's own releases.
    local download_url="https://github.com/${REPO}/releases/latest/download/${asset_name}"
    if [ -n "$version" ]; then
        download_url="https://github.com/${REPO}/releases/download/${version}/${asset_name}"
    fi
    local temp_file
    temp_file=$(mktemp)
    info "Downloading from: $download_url"
    if ! curl -fsSL -o "$temp_file" "$download_url"; then
        rm -f "$temp_file"
        error "Download failed: $download_url. $BUILD_HINT"
    fi
    chmod +x "$temp_file"
    if ! is_gh_validator "$temp_file"; then
        rm -f "$temp_file"
        error "The downloaded file is not a gh-validator binary for this platform. $BUILD_HINT"
    fi
    install_binary "$temp_file" "$install_path"
    rm -f "$temp_file"
}

finalize_install() {
    local install_path="$1"

    # Check if hardened mode is active (wrapper-guard setup has been run)
    local guard_dir="/usr/lib/wrapper-guard"
    if [ -f "$guard_dir/gh.real" ]; then
        info "Hardened mode detected"
        echo ""
        echo "Wrapper-guard setup has been run. The wrapper should be"
        echo "installed at /usr/bin/gh, not ~/.local/bin/gh."
        echo ""
        echo "To update the hardened wrapper, re-run the setup script:"
        echo "  sudo bash automation/setup/security/setup-wrapper-guard.sh"
        echo ""
        echo "The binary has been installed to $install_path"
        echo "but will not take effect until the setup script is re-run."
        echo ""
        return 0
    fi

    # Check if install directory is in PATH
    if [[ ":$PATH:" != *":$INSTALL_DIR:"* ]]; then
        warn "$INSTALL_DIR is not in your PATH"
        echo ""
        echo "Add the following to your shell configuration (~/.bashrc, ~/.zshrc, etc.):"
        echo ""
        echo "    export PATH=\"\$HOME/.local/bin:\$PATH\""
        echo ""
    fi

    # Verify installation
    if [ -x "$install_path" ]; then
        info "Installation complete!"
        echo ""
        echo "The gh-validator is now installed as 'gh' and will shadow the real gh CLI."
        echo "It will automatically find and call the real gh binary after validation."
        echo ""
        echo "To verify, run: which gh"
        echo "Expected output: $install_path"
    else
        error "Installation verification failed"
    fi
}

main "$@"
