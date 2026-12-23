# MCP Servers

One crate per server. [`mcp_core_rust`](mcp_core_rust/README.md) provides the
protocol, transports and authentication for all of them.

## Code quality and agents

| Server | HTTP port | Purpose |
|--------|-----------|---------|
| [`mcp_code_quality`](mcp_code_quality/README.md) | 8010 | Formatting, linting, tests, type checks, security scans |
| [`mcp_opencode`](mcp_opencode/README.md) | 8014 | OpenCode through OpenRouter |
| [`mcp_crush`](mcp_crush/README.md) | 8015 | Crush through OpenRouter |
| [`mcp_github_board`](mcp_github_board/README.md) | 8022 | GitHub Projects v2 board |
| [`mcp_agentcore_memory`](mcp_agentcore_memory/README.md) | 8023 | Agent memory in ChromaDB |
| [`mcp_memory_explorer`](mcp_memory_explorer/README.md) | 8028 | Read-only process memory inspection (native binary) |

## Content

| Server | HTTP port | Purpose |
|--------|-----------|---------|
| [`mcp_content_creation`](mcp_content_creation/README.md) | 8011 | LaTeX, TikZ, PDF previews, Manim |
| [`mcp_meme_generator`](mcp_meme_generator/README.md) | 8016 | Captioned memes |
| [`mcp_blender`](mcp_blender/README.md) | 8017 | Headless Blender |
| [`mcp_elevenlabs_speech`](mcp_elevenlabs_speech/README.md) | 8018 | Text to speech and sound effects |
| [`mcp_video_editor`](mcp_video_editor/README.md) | 8019 | Video analysis, editing and captions |
| [`mcp_reaction_search`](mcp_reaction_search/README.md) | 8024 | Reaction image search |
| [`mcp_sprite_sheet`](mcp_sprite_sheet/README.md) | 8027 | Pixel art and sprite sheets |

## Desktop, avatar and lab

| Server | HTTP port | Purpose |
|--------|-----------|---------|
| [`mcp_virtual_character`](mcp_virtual_character/README.md) | 8025 | VRChat avatar and audio |
| [`mcp_desktop_control`](mcp_desktop_control/README.md) | 8026 | Mouse, keyboard, windows, screenshots |
| [`mcp_bioforge`](mcp_bioforge/README.md) | 8030 | Lab automation against simulated hardware |

## Remote machines

| Server | HTTP port | Purpose |
|--------|-----------|---------|
| [`mcp_gaea2`](mcp_gaea2/README.md) | 8007 | Terrain generation (Windows host) |
| [`mcp_comfyui`](mcp_comfyui/README.md) | 8013 | Image generation (GPU host) |
| [`mcp_ai_toolkit`](mcp_ai_toolkit/README.md) | 8020 | LoRA training (GPU host) |

## Legacy

[`mcp_codex`](mcp_codex/README.md) and [`mcp_gemini`](mcp_gemini/README.md) are
kept for reference and must not be enabled. See the
[agent matrix](../../docs/agents/agent-matrix.md#legacy-agents-gemini-and-codex-not-allowed).

## Running

Agents start most servers over STDIO from `.mcp.json`; `.mcp.json.full` lists
more of them. For HTTP, pass a port:

```bash
docker compose --profile services run --rm -T mcp-sprite-sheet mcp-sprite-sheet --mode stdio
docker compose --profile services up -d mcp-sprite-sheet    # HTTP
```

In HTTP mode a server listens on all interfaces and accepts anyone unless
`MCP_AUTH_TOKEN` is set. Set it, or bind to `127.0.0.1` with `--host`, on a
network you do not control.

Architecture, tool lists and configuration: [`docs/mcp/`](../../docs/mcp/README.md).
