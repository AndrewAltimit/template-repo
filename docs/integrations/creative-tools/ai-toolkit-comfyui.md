# Training LoRAs with AI Toolkit and Using Them in ComfyUI

Both tools run on the GPU machine (`192.168.0.222`), each with an MCP server beside it:

| Service | Web UI | MCP server | Reference |
|---------|--------|------------|-----------|
| AI Toolkit | `:8675` | `:8020` | [`mcp_ai_toolkit`](../../../tools/mcp/mcp_ai_toolkit/README.md) |
| ComfyUI | `:8188` | `:8013` | [`mcp_comfyui`](../../../tools/mcp/mcp_comfyui/README.md) |

The READMEs describe every tool and parameter. This page covers the path from images to a picture made with your own LoRA.

## Calling the tools

MCP clients connect to `http://192.168.0.222:8020/messages` and `http://192.168.0.222:8013/messages`. From a shell, use the REST endpoint:

```bash
curl -X POST http://192.168.0.222:8020/mcp/execute \
  -H 'Content-Type: application/json' \
  -d '{"tool": "list_model_presets", "arguments": {}}'
```

If the server was started with `MCP_AUTH_TOKEN`, add `-H "Authorization: Bearer $MCP_AUTH_TOKEN"`.

## 1. Train

1. **Pick a base model** with `list_model_presets`. FLUX.1 and SD 3.5 are gated on Hugging Face: accept the license there and set `HF_TOKEN` for the AI Toolkit container.
2. **Upload images** with `upload_dataset`. Each image can carry a `caption`, saved as a `.txt` file next to it.
3. **Create a config** with `create_training_config`:

   ```json
   {
     "name": "pixel_cat",
     "dataset_path": "pixel_cat_images",
     "preset": "flux-dev",
     "steps": 1000,
     "trigger_word": "pixel_cat",
     "low_vram": true,
     "prompts": ["pixel_cat, a snowshoe cat sitting on a windowsill"]
   }
   ```

   `dataset_path` accepts the dataset name or an absolute path. Use the trigger word in the sample prompts.
4. **Check it** with `validate_config`, then `start_training`. It returns a `job_id`.
5. **Follow it** with `get_training_status` and `get_training_samples`. A failed job has an `error_hint`; the full log is in `get_training_logs`.

The finished weights are `<outputs>/<name>/<name>.safetensors`, listed by `list_exported_models`.

## 2. Move the LoRA to ComfyUI

ComfyUI only sees files in its own `models/loras` directory. See [LoRA Transfer](lora-transfer.md).

## 3. Generate

```json
{
  "tool": "generate_image",
  "arguments": {
    "prompt": "pixel_cat, birthday cake with candles",
    "workflow": "flux_with_lora",
    "lora_name": "pixel_cat.safetensors",
    "lora_strength": 1.0
  }
}
```

The LoRA must match the model family it was trained on. For SDXL, use a workflow of your own with a `LoraLoader` node, passed as `workflow`.

## FLUX is not Stable Diffusion

The built-in FLUX templates already follow these rules. They matter when you write a workflow yourself:

| Setting | FLUX | SD / SDXL |
|---------|------|-----------|
| Guidance | `FluxGuidance` node, about 3.5, on the positive prompt | `cfg` on the sampler, about 7 |
| `cfg` | 1.0 | about 7 |
| Sampler / scheduler | `heunpp2` / `simple` in the templates | `dpmpp_2m` / `karras` in the templates |
| Negative prompt | An empty `CLIPTextEncode`; the input cannot be missing | Your negative text |

`LoraLoader` sits between the checkpoint loader and everything else: take both the model **and** the CLIP output from it.

## Problems

| Symptom | Cause |
|---------|-------|
| "Value not in list" for the LoRA | The file is not in ComfyUI's `models/loras`. Check `list_models` with `type: lora` |
| "'NoneType' object is not iterable" | The sampler has no negative input. Connect an empty `CLIPTextEncode` |
| The LoRA has no effect | The trigger word is missing, or the model or CLIP link bypasses `LoraLoader` |
| Training stops at once with a download error | The base model is gated and `HF_TOKEN` is missing or lacks access |
| `start_training` refuses | Another job is using the GPU |
