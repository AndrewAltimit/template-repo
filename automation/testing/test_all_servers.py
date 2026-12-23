#!/usr/bin/env python3
"""Smoke test for MCP servers that are running in HTTP mode.

For each server: /health answers, /mcp/tools lists tools, and one harmless
status tool succeeds. Start servers first, for example:

    docker compose --profile services up -d mcp-code-quality
    python automation/testing/test_all_servers.py mcp-code-quality

Named servers must be running. Without names, every local server is tried and
the ones that are not running are skipped. Exits 1 if any check fails, or if
nothing was tested.

Inside a container on the compose network, servers are reached by service
name; anywhere else, on localhost. The remote servers (gaea2, comfyui,
ai-toolkit) are only checked when named.
"""

import argparse
import json
import os
from pathlib import Path
import sys
from typing import Any, Dict, Optional, Tuple
import urllib.error
import urllib.request

# compose service -> (HTTP port, status tool or None, checked by default)
SERVERS: Dict[str, Tuple[int, Optional[str], bool]] = {
    "mcp-code-quality": (8010, "get_status", True),
    "mcp-content-creation": (8011, "content_creation_status", True),
    "mcp-opencode": (8014, "opencode_status", True),
    "mcp-crush": (8015, "crush_status", True),
    "mcp-meme-generator": (8016, None, True),
    "mcp-blender": (8017, "blender_status", True),
    "mcp-elevenlabs-speech": (8018, None, True),
    "mcp-video-editor": (8019, None, True),
    "mcp-github-board": (8022, None, True),
    "mcp-agentcore-memory": (8023, None, True),
    "mcp-reaction-search": (8024, "reaction_search_status", True),
    "mcp-virtual-character": (8025, "list_backends", True),
    "mcp-desktop-control": (8026, None, True),
    "mcp-sprite-sheet": (8027, None, True),
    "mcp-gaea2": (8007, None, False),
    "mcp-comfyui": (8013, None, False),
    "mcp-ai-toolkit": (8020, None, False),
}
TIMEOUT = 15


class NotRunning(Exception):
    """Nothing accepts connections at the server's address."""


def request(url: str, body: Optional[Dict[str, Any]] = None) -> Any:
    """GET, or POST `body`, and parse the JSON answer."""
    headers = {"Content-Type": "application/json"}
    if token := os.environ.get("MCP_AUTH_TOKEN"):
        headers["Authorization"] = f"Bearer {token}"
    data = None if body is None else json.dumps(body).encode()
    try:
        with urllib.request.urlopen(urllib.request.Request(url, data, headers), timeout=TIMEOUT) as response:
            return json.load(response)
    except urllib.error.HTTPError:
        raise
    except urllib.error.URLError as e:
        raise NotRunning(f"{url}: {e.reason}") from e


def check(base_url: str, status_tool: Optional[str]) -> str:
    """Check one server; returns a summary, raises on any failure."""
    request(f"{base_url}/health")
    listing = request(f"{base_url}/mcp/tools")
    tools = {t["name"] for t in (listing["tools"] if isinstance(listing, dict) else listing)}
    if not tools:
        raise ValueError("no tools listed")
    if status_tool is None:
        return f"{len(tools)} tools"
    if status_tool not in tools:
        raise ValueError(f"{status_tool} is not among its tools")
    result = request(f"{base_url}/mcp/execute", {"tool": status_tool, "arguments": {}})
    if not result.get("success"):
        raise ValueError(f"{status_tool} failed: {result.get('error', result)}")
    return f"{len(tools)} tools, {status_tool} ok"


def main() -> int:
    parser = argparse.ArgumentParser(description="Smoke test running MCP servers over HTTP")
    parser.add_argument("servers", nargs="*", metavar="server", help=f"one of: {', '.join(SERVERS)}")
    args = parser.parse_args()
    if unknown := [s for s in args.servers if s not in SERVERS]:
        parser.error(f"unknown server: {', '.join(unknown)}")

    in_container = Path("/.dockerenv").exists()
    tested = failed = 0
    for name in args.servers or [s for s, (_, _, default) in SERVERS.items() if default]:
        port, status_tool, _ = SERVERS[name]
        base_url = f"http://{name if in_container else 'localhost'}:{port}"
        try:
            summary = check(base_url, status_tool)
        except NotRunning as e:
            if args.servers:
                failed += 1
                print(f"FAIL {name}: not running ({e})")
            else:
                print(f"SKIP {name}: not running")
            continue
        except Exception as e:  # one broken server must not hide the others
            failed += 1
            print(f"FAIL {name}: {type(e).__name__}: {e}")
        else:
            print(f"PASS {name}: {summary}")
        tested += 1

    print(f"{tested} tested, {failed} failed")
    if tested == 0:
        print("Nothing was tested: start a server first")
    return 1 if failed or tested == 0 else 0


if __name__ == "__main__":
    sys.exit(main())
