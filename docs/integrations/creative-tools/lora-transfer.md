# LoRA Transfer from AI Toolkit to ComfyUI

AI Toolkit writes trained weights to its outputs directory. ComfyUI loads LoRAs only from `models/loras`. Both services run on the same machine (`192.168.0.222`), so copying the file there is the simplest way.

## Copy on the server

```bash
# Container names: docker compose ps
docker cp <ai-toolkit-container>:/ai-toolkit/outputs/pixel_cat/pixel_cat.safetensors .
docker cp pixel_cat.safetensors <comfyui-container>:/comfyui/models/loras/
```

This has no size limit.

## Copy through the MCP servers

Use this when you have no shell on the server.

1. `list_exported_models` on AI Toolkit gives the model name, for example `pixel_cat/pixel_cat`.
2. `download_model` returns the file as base64. In one call it handles up to 100 MB; for larger files pass `offset` and `chunk_size` and repeat with `next_offset` until `complete` is true. The last chunk includes the `sha256` of the whole file.
3. `upload_lora` on ComfyUI takes the whole file in **one** request:

   ```json
   {"tool": "upload_lora", "arguments": {"filename": "pixel_cat.safetensors", "data": "<base64>"}}
   ```

There is no chunked upload. Over HTTP, `upload_lora` accepts files up to about 190 MB; raise `MCP_MAX_BODY_BYTES` on the ComfyUI server for more, or copy the file on the server.

If you download in chunks, decode each chunk and join the bytes before encoding the file again. Joining the base64 texts does not give a valid file.

## Check

`list_models` with `type: lora` on ComfyUI shows what it can load. Then see [Generate](ai-toolkit-comfyui.md#3-generate).
