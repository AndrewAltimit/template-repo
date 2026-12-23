#!/bin/bash
# git-guard installation script
# Installs the git-guard wrapper to intercept dangerous git operations

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
INSTALL_DIR="${HOME}/.local/bin"
BINARY_NAME="git"

echo "============================================"
echo "git-guard Installation"
echo "============================================"
echo ""

# Always (re)build when cargo is available so a stale target/release binary
# from an older checkout is never installed. Incremental builds are cheap.
BINARY_PATH="${SCRIPT_DIR}/target/release/git"
if command -v cargo >/dev/null 2>&1; then
    echo "Building git-guard (release)..."
    # --target-dir: a CARGO_TARGET_DIR in the environment must not leave an old
    # binary at the path we install from.
    (cd "$SCRIPT_DIR" && cargo build --release --target-dir "${SCRIPT_DIR}/target")
    echo "Build complete."
elif [ -f "$BINARY_PATH" ]; then
    echo "WARNING: cargo not found; installing existing binary: $BINARY_PATH"
else
    echo "ERROR: cargo not found and no prebuilt binary at $BINARY_PATH"
    exit 1
fi

# Verify binary exists after build attempt
if [ ! -f "$BINARY_PATH" ]; then
    echo "ERROR: Failed to build git-guard binary"
    exit 1
fi

# Create install directory
echo ""
echo "Installing to: ${INSTALL_DIR}/${BINARY_NAME}"
mkdir -p "$INSTALL_DIR"

# Copy binary
rm -f "${INSTALL_DIR}/${BINARY_NAME}"
cp "$BINARY_PATH" "${INSTALL_DIR}/${BINARY_NAME}"
chmod +x "${INSTALL_DIR}/${BINARY_NAME}"

echo "Binary installed successfully."

# Check if hardened mode is active (wrapper-guard setup has been run)
GUARD_DIR="/usr/lib/wrapper-guard"
if [ -f "$GUARD_DIR/git.real" ]; then
    echo ""
    echo "============================================"
    echo "Hardened mode detected"
    echo "============================================"
    echo ""
    echo "Wrapper-guard setup has been run. The wrapper should be"
    echo "installed at /usr/bin/git, not ~/.local/bin/git."
    echo ""
    echo "To update the hardened wrapper, re-run the setup script:"
    echo "  sudo bash automation/setup/security/setup-wrapper-guard.sh"
    echo ""
    echo "The binary has been installed to ${INSTALL_DIR}/${BINARY_NAME}"
    echo "but will not take effect until the setup script is re-run."
    echo ""
    exit 0
fi

# Check PATH
echo ""
echo "Checking PATH configuration..."

if [[ ":$PATH:" == *":${INSTALL_DIR}:"* ]]; then
    # Check if it comes BEFORE /usr/bin
    INSTALL_DIR_POS=$(echo "$PATH" | tr ':' '\n' | grep -n "^${INSTALL_DIR}$" | cut -d: -f1 | head -1)
    USR_BIN_POS=$(echo "$PATH" | tr ':' '\n' | grep -n "^/usr/bin$" | cut -d: -f1 | head -1)

    if [ -n "$INSTALL_DIR_POS" ] && [ -n "$USR_BIN_POS" ]; then
        if [ "$INSTALL_DIR_POS" -lt "$USR_BIN_POS" ]; then
            echo "PATH is correctly configured (${INSTALL_DIR} comes before /usr/bin)"
        else
            echo ""
            echo "WARNING: ${INSTALL_DIR} is in PATH but AFTER /usr/bin"
            echo "git-guard will NOT intercept git commands!"
            echo ""
            echo "Add this to the TOP of your ~/.bashrc or ~/.zshrc:"
            echo ""
            echo "    export PATH=\"\$HOME/.local/bin:\$PATH\""
            echo ""
        fi
    else
        echo "PATH configured, but could not verify order."
    fi
else
    echo ""
    echo "WARNING: ${INSTALL_DIR} is NOT in your PATH"
    echo ""
    echo "Add this line to your ~/.bashrc or ~/.zshrc:"
    echo ""
    echo "    export PATH=\"\$HOME/.local/bin:\$PATH\""
    echo ""
    echo "Then reload your shell:"
    echo ""
    echo "    source ~/.bashrc  # or source ~/.zshrc"
    echo ""
fi

# Verify installation
echo ""
echo "============================================"
echo "Verifying installation..."
echo "============================================"
echo ""

# Test that our git intercepts correctly
if [ -x "${INSTALL_DIR}/${BINARY_NAME}" ]; then
    echo "Testing git-guard..."

    # Test that it blocks force push. The wrapper refuses before running the
    # real git, and --dry-run keeps this harmless even if something is off.
    if "${INSTALL_DIR}/${BINARY_NAME}" push --force --dry-run 2>&1 | grep -q "GIT-GUARD"; then
        echo "Force push blocking: WORKING"
    else
        echo "Force push blocking: Could not verify (may need PATH update)"
    fi

    # Test that normal commands pass through
    if "${INSTALL_DIR}/${BINARY_NAME}" --version >/dev/null 2>&1; then
        echo "Normal git commands: WORKING"
        echo ""
        echo "Git version via git-guard:"
        "${INSTALL_DIR}/${BINARY_NAME}" --version
    else
        echo "Normal git commands: FAILED"
        echo "There may be an issue finding the real git binary."
    fi
fi

echo ""
echo "============================================"
echo "Installation complete!"
echo "============================================"
echo ""
echo "git-guard will block:"
echo "  - Force push (--force/-f, --force-with-lease, +refspec, --mirror)"
echo "  - Skipped hooks (--no-verify, commit -n, core.hooksPath overrides)"
echo "  - Pushes that can update main/master (incl. HEAD, --all, --prune)"
echo "See tools/rust/git-guard/README.md for the full list."
echo ""
echo "To bypass when needed, a human can run the real git binary directly"
echo "(the blocked-operation message prints its path)."
echo ""
echo "For maximum hardening, run the wrapper-guard setup:"
echo "  sudo bash automation/setup/security/setup-wrapper-guard.sh"
echo ""
