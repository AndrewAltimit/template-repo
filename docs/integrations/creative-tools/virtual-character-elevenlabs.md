# Virtual Character and ElevenLabs: Making an Avatar Speak

This is the short, practical guide to giving a VRChat avatar a voice with two MCP servers: `virtual-character` (18 tools) and `elevenlabs-speech` (7 tools). The [Virtual Character System Guide](../ai-services/Virtual_Character_System_Guide.tex) (version 3.0, December 2026) covers the whole system, including design proposals, timing, costs, and known gaps.

Checked against the source code (Virtual Character server 1.1.0) and vendor pages on December 22, 2026. The example calls were replayed against a UDP listener standing in for VRChat, not against a live VRChat client or the ElevenLabs API.

## How It Fits Together

The two servers do not call each other. The agent asks ElevenLabs for speech, gets a file path back, and passes that file to the Virtual Character server.

```mermaid
flowchart LR
    A[Agent] -->|text with tags| E[elevenlabs-speech<br/>synthesize_speech]
    E -->|file path| A
    A -->|path and text| P[virtual-character<br/>play_audio]
    P --> V[VLC, ffplay, or PowerShell]
    V --> M[VoiceMeeter]
    M -->|microphone| R[VRChat<br/>voice and lip-sync]
    P -->|OSC: emote| R
```

VRChat accepts no audio over OSC and makes its own lip-sync from the microphone. The available backends are `vrchat_remote` and `mock`; there is no Unity or Blender backend.

## Setup

Run the Virtual Character server **natively on the Windows PC that runs VRChat**. In Docker or on another machine it can still send emotes and movement, but no speech.

```powershell
cd tools\mcp\mcp_virtual_character
cargo build --release
.\target\release\mcp-virtual-character.exe --mode standalone --port 8025 --backend vrchat_remote
```

Start the speech server with Docker. It needs `ELEVENLABS_API_KEY` in `.env` and serves port 8018:

```bash
docker compose --profile services up -d mcp-elevenlabs-speech
```

Then route the sound: install [VoiceMeeter](../../../tools/mcp/mcp_virtual_character/docs/VOICEMEETER_SETUP.md) and VLC, enable output B1, and choose *VoiceMeeter Output* as VRChat's microphone. Turn on OSC in VRChat's Action Menu.

Both servers are in `.mcp.json.full`, not in the default `.mcp.json`.

> **Security.** In HTTP mode the server listens on all interfaces without authentication, and `play_audio` downloads any HTTP or HTTPS address it is given. Allow port 8025 only from the agent's machine, or use `--mode stdio` on one PC.

## Speak One Line

```jsonc
// 1. elevenlabs-speech
{"tool": "synthesize_speech", "arguments": {
  "text": "[laughs] Good to see you again. [whispers] I kept your seat.",
  "model": "eleven_v3",
  "voice_id": "<a voice you own>",
  "preset": "emotional_dialogue"
}}
// returns "local_path": "/output/2026-12-22/speech_20261222_101500_1a2b3c4d.mp3"

// 2. virtual-character
{"tool": "set_backend", "arguments": {"backend": "vrchat_remote"}}
{"tool": "play_audio", "arguments": {
  "audio_data": "outputs/elevenlabs_speech/2026-12-22/speech_20261222_101500_1a2b3c4d.mp3",
  "text": "[laughs] Good to see you again. [whispers] I kept your seat."
}}
```

- **Translate the path.** The Docker speech server reports `/output/...`; on the host that is `outputs/elevenlabs_speech/...`. Passing `local_path` unchanged fails with "Audio file not found". Relative paths are resolved from the server's working directory, so start it in the repository root or use a full path. Files must be inside `outputs/`, `/tmp`, the system temporary folder, or a folder listed in `VIRTUAL_CHARACTER_AUDIO_DIRS`.
- **On two machines,** share the output folder, serve it over HTTP inside your network, or run the speech server on the VRChat PC too. Base64 works, but a 48 KB clip adds about 64,000 characters to the agent's context.
- **Read the result.** `played: false` means nobody heard it, and `notes` says why. Use `duration` to wait before the next clip, because a second clip plays over the first.

## Models and Voices

Pass `model` explicitly. The code defaults to `eleven_v3`, but `docker-compose.yml` and `.mcp.json.full` set `eleven_multilingual_v2`, which may read tags aloud.

| Model | Price per 1,000 characters | Vendor latency | Characters per request | With this server |
|---|---|---|---|---|
| `eleven_v3` | $0.08 | not stated | 5,000 | Code default. Supports tags |
| `eleven_multilingual_v2` | $0.08 | not stated | 10,000 | Docker default. No tags |
| `eleven_flash_v2_5` | $0.04 | about 100 ms | 40,000 | No tags |
| `eleven_v4` | $0.08 | not stated | 100,000 | Not integrated (Text to Dialogue API) |
| `eleven_v4_turbo` | $0.04 | about 100 ms | not listed | Not integrated (Text to Dialogue websocket) |

Sources: ElevenLabs [models](https://elevenlabs.io/docs/overview/models) and [API pricing](https://elevenlabs.io/pricing/api), December 22, 2026. The latencies are vendor medians without application and network time. The speech server does not stream: it returns only when the whole file is saved, so short clips start sooner.

> **Default voices expire on December 31, 2026,** [according to ElevenLabs](https://elevenlabs.io/docs/overview/capabilities/voices). The speech server falls back to one of them, `george`. Set `ELEVENLABS_DEFAULT_VOICE` to a voice you own, or pick one with `list_voices`.

Voice settings are top-level arguments of `synthesize_speech`: `stability`, `similarity_boost`, `style`, `speed`, and `use_speaker_boost`. Explicit values override a `preset`. With `eleven_v3`, stability is rounded to 0.0, 0.5, or 1.0.

## Tags, Emotions, and Emotes

The server recognizes 100 tags and maps them to ten emotions. A clip shows only its strongest tag. Unknown tags are skipped.

| Emotion | VRChat emote | Example tags (strength) |
|---|---|---|
| `neutral` | 0, clears | `[thoughtfully]` 0.4, `[hmm]` 0.2 |
| `happy` | 4, cheer | `[laughs]` 0.8, `[chuckles]` 0.5 |
| `sad` | 7, sadness | `[crying]` 0.9, `[sighs]` 0.4 |
| `angry` | 3, point | `[shouts]` 0.9, `[frustrated]` 0.5 |
| `surprised` | 6, backflip | `[shocked]` 0.9, `[awkwardly]` 0.3 |
| `fearful` | 8, die | `[gasps]` 0.7, `[nervously]` 0.5 |
| `excited` | 5, dance | `[excited]` 0.9, `[cheers]` 0.9 |
| `disgusted` | none | `[disgusted]` 0.7 |
| `contemptuous` | none | `[sarcastically]` 0.6 |
| `calm` | none | `[calmly]` 0.6, `[whispers]` 0.4 |

The strength only picks the winning tag. VRChat receives the same message at any intensity.

Emotes behave like switches, which leads to four rules:

1. Send an emotion when it changes, not with every reply. A second `happy` within ten seconds turns the first off. Emotions from `play_audio` tags never do this.
2. Send a gesture or an emotion, not both. The gesture wins, even one that shows nothing, such as `shrug`.
3. Movement ends the current emote.
4. Emotes are coarse: `[gasps]` makes the avatar fall down dead. For subtler expression, set `use_vrcemote` to `false` and drive the avatar's own parameters through `parameters.avatar_params`.

## Perform a Sequence

Sequences fire events at fixed times, so the agent does not have to time its calls.

```jsonc
{"tool": "create_sequence", "arguments": {"name": "greeting"}}
{"tool": "add_sequence_event", "arguments": {
  "event_type": "parallel", "timestamp": 0.0, "parallel_events": [
    {"event_type": "animation", "animation_params": {"gesture": "wave"}},
    {"event_type": "audio", "text": "Welcome back.",
     "audio_data": "outputs/elevenlabs_speech/2026-12-22/hello.wav"}]}}
{"tool": "add_sequence_event", "arguments": {
  "event_type": "movement", "timestamp": 2.0, "duration": 1.5,
  "movement_params": {"move_forward": 0.3, "duration": 1.5}}}
{"tool": "add_sequence_event", "arguments": {
  "event_type": "expression", "timestamp": 3.6, "expression": "happy"}}
{"tool": "add_sequence_event", "arguments": {
  "event_type": "wait", "timestamp": 3.6, "wait_duration": 3.0}}
{"tool": "play_sequence", "arguments": {}}
```

- The avatar is reset at the start and end. The final `wait` keeps the cheer visible until then.
- Give a movement event its own `duration`. The one inside `movement_params` does not lengthen the sequence, and the closing reset would cut the movement short.
- `wait` extends the end of the sequence. It does not delay other events.
- `get_sequence_status` reports failed events. A failure does not stop the rest.

## Test Without VRChat

```jsonc
{"tool": "set_backend", "arguments": {"backend": "mock"}}
{"tool": "send_animation", "arguments": {"emotion": "happy"}}
{"tool": "get_backend_status", "arguments": {}}
```

The mock backend checks and records calls and plays nothing. The server's 90 unit tests run offline with `cargo test` in `tools/mcp/mcp_virtual_character/`. For detailed logs, start the server with `--log-level debug`.

## Troubleshooting

| Symptom | What to check |
|---|---|
| Avatar does not respond | OSC is on; port 9000 is open; `vrchat_responding` is true after moving in-game |
| `played: false` | Read `notes`: the server is in Docker or on another machine, or no player is installed |
| Heard locally, not in VRChat | VRChat's microphone is VoiceMeeter Output, B1 is on, and you are not muted |
| Tags are read aloud | Pass `"model": "eleven_v3"` |
| Audio file not found | Replace `/output/` with `outputs/elevenlabs_speech/` and check the working directory |
| Emote flickers off | The same emotion was sent twice |
| Emotion accepted, nothing shown | `calm`, `disgusted`, and `contemptuous` have no emote, or a gesture was sent with it |
| Speech will not stop | No tool stops audio already playing, not even `panic_reset`. Mute the VoiceMeeter strip and keep clips short |

## Tool Reference

**virtual-character:** `set_backend`, `disconnect_backend`, `list_backends`, `get_backend_status`, `get_avatar_state`, `send_animation`, `send_vrcemote`, `execute_behavior`, `reset`, `play_audio`, `create_sequence`, `add_sequence_event`, `play_sequence`, `pause_sequence`, `resume_sequence`, `stop_sequence`, `get_sequence_status`, `panic_reset`.

**elevenlabs-speech:** `synthesize_speech`, `generate_sound_effect`, `list_voices`, `get_user_subscription`, `get_models`, `list_presets`, `clear_cache`.

## Related Documentation

- [Virtual Character server](../../../tools/mcp/mcp_virtual_character/README.md): every parameter and setting
- [ElevenLabs Speech server](../../../tools/mcp/mcp_elevenlabs_speech/README.md)
- [Audio and sequencing](../../../tools/mcp/mcp_virtual_character/docs/AUDIO_SEQUENCING.md)
- [VRChat setup](../../../tools/mcp/mcp_virtual_character/docs/VRCHAT_SETUP.md)
- [VoiceMeeter setup](../../../tools/mcp/mcp_virtual_character/docs/VOICEMEETER_SETUP.md)
