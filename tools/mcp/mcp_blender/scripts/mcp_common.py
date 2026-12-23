"""Shared runtime helpers for the Blender MCP scripts.

Every operation script is launched by the Rust server as::

    blender --background --factory-startup --python-exit-code 1 \
        --python <script>.py -- <args.json> <job_id>

and communicates back through exactly one machine-readable line on stdout::

    MCP_RESULT:{"success": true, ...}

``success: false`` comes with an ``error`` message, and ``ignored_settings``
lists free-form settings the operation did not use.

The Rust side looks for the *last* line carrying that marker, so Blender's
own log noise (and anything else a script prints) never breaks parsing.

Long-running operations (render, bake) also publish progress to a small JSON
status file in ``$BLENDER_MCP_JOBS_DIR`` (see :func:`update_status`), which
the server polls to report job progress.

Arguments are always passed through a JSON *file* (never inline on the
command line) so that large payloads cannot hit the kernel's per-argument
size limit and are never visible in ``ps`` output. For ad-hoc debugging the
legacy forms ``-- '<json>'`` and ``-- --args '<json>'`` are still accepted.
"""

import hashlib
import json
import os
from pathlib import Path
import re
import sys
import traceback

RESULT_MARKER = "MCP_RESULT:"
DEFAULT_JOBS_DIR = "/app/outputs/jobs"


class ScriptError(Exception):
    """A user-facing failure; its message is returned to the MCP client verbatim."""


class _Settings(dict):
    """A dict that remembers which keys an operation looked at.

    Free-form settings are passed through by the server; reporting the keys
    nobody read tells the client about typos and unsupported options.
    """

    def __init__(self, *args):
        super().__init__(*args)
        self.used = set()

    def __getitem__(self, key):
        self.used.add(key)
        return super().__getitem__(key)

    def __contains__(self, key):
        self.used.add(key)
        return super().__contains__(key)

    def get(self, key, default=None):
        self.used.add(key)
        return super().get(key, default)


def _track_settings(args):
    """Wrap the free-form parts of ``args``; returns ``[(label prefix, settings)]``."""
    tracked = []
    for name in ("settings", "parameters", "material"):
        if isinstance(args.get(name), dict):
            args[name] = _Settings(args[name])
            tracked.append(("", args[name]))
    if isinstance(args.get("objects"), list):
        args["objects"] = [_Settings(o) if isinstance(o, dict) else o for o in args["objects"]]
        tracked.extend((f"objects[{i}].", o) for i, o in enumerate(args["objects"]) if isinstance(o, dict))
    return tracked


def parse_cli(argv=None):
    """Parse ``(args_dict, job_id)`` from the arguments after Blender's ``--``."""
    argv = list(sys.argv if argv is None else argv)
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    if not argv:
        raise ScriptError("usage: blender --python <script>.py -- <args.json> [job_id]")

    job_id = "adhoc"
    if argv[0] == "--args" and len(argv) >= 2:
        # Legacy argparse form: -- --args '<json>'
        payload = json.loads(argv[1])
    elif argv[0].lstrip().startswith("{"):
        # Legacy inline form: -- '<json>'
        payload = json.loads(argv[0])
    else:
        with open(argv[0], "r", encoding="utf-8") as handle:
            payload = json.load(handle)
        if len(argv) >= 2:
            job_id = argv[1]

    if not isinstance(payload, dict):
        raise ScriptError("script arguments must be a JSON object")
    return payload, str(payload.get("job_id", job_id))


def emit(result):
    """Print the single machine-readable result line."""
    sys.stdout.write(RESULT_MARKER + json.dumps(result, default=str) + "\n")
    sys.stdout.flush()


def jobs_dir():
    """Directory for job status files, shared with the Rust server."""
    return Path(os.environ.get("BLENDER_MCP_JOBS_DIR", DEFAULT_JOBS_DIR))


def update_status(job_id, status, progress=0, message="", output_path=None):
    """Best-effort progress report for long-running jobs; never raises."""
    try:
        directory = jobs_dir()
        directory.mkdir(parents=True, exist_ok=True)
        data = {"status": status, "progress": int(progress), "message": message}
        if output_path:
            data["output_path"] = output_path
        target = directory / f"{job_id}.status"
        tmp = directory / f"{job_id}.status.tmp"
        tmp.write_text(json.dumps(data), encoding="utf-8")
        os.replace(tmp, target)
    except Exception as exc:  # noqa: BLE001 - progress must never fail a job
        print(f"warning: could not write job status: {exc}", file=sys.stderr)


def _engine_accepted(identifier):
    """True if the current scene accepts ``identifier`` as its render engine.

    The engine enum is dynamic (Cycles registers itself as an add-on), so the
    static RNA enum on the type does not list it; probing an instance does.
    """
    import bpy  # pylint: disable=import-outside-toplevel

    render = bpy.context.scene.render
    previous = render.engine
    try:
        render.engine = identifier
    except TypeError:
        return False
    render.engine = previous
    return True


def available_engines():
    """Render engine identifiers supported by the running Blender build."""
    candidates = ["BLENDER_EEVEE_NEXT", "BLENDER_EEVEE", "BLENDER_WORKBENCH", "CYCLES"]
    return [c for c in candidates if _engine_accepted(c)]


def resolve_engine(name, default="CYCLES"):
    """Map user-facing engine names onto what this Blender version accepts.

    Blender 4.2-4.x calls EEVEE ``BLENDER_EEVEE_NEXT`` while older and newer
    releases use ``BLENDER_EEVEE``; clients should not have to care.
    """
    engines = available_engines()
    wanted = str(name or default).upper()
    aliases = {
        "EEVEE": ["BLENDER_EEVEE_NEXT", "BLENDER_EEVEE"],
        "BLENDER_EEVEE": ["BLENDER_EEVEE", "BLENDER_EEVEE_NEXT"],
        "BLENDER_EEVEE_NEXT": ["BLENDER_EEVEE_NEXT", "BLENDER_EEVEE"],
        "WORKBENCH": ["BLENDER_WORKBENCH"],
        "BLENDER_WORKBENCH": ["BLENDER_WORKBENCH"],
        "CYCLES": ["CYCLES"],
    }
    for candidate in aliases.get(wanted, [wanted]):
        if candidate in engines:
            return candidate
    raise ScriptError(f"Unsupported render engine '{name}'. Available: {', '.join(engines)}")


def is_eevee(engine):
    """True for any EEVEE engine identifier."""
    return engine.startswith("BLENDER_EEVEE")


def open_project(path):
    """Open a .blend file, failing with a clear message when it is missing."""
    import bpy  # pylint: disable=import-outside-toplevel

    if not path:
        raise ScriptError("No project path supplied")
    if not Path(path).is_file():
        raise ScriptError(f"Project file not found: {path}")
    bpy.ops.wm.open_mainfile(filepath=path)


def save_project(path=None):
    """Save the current file (optionally to a new path)."""
    import bpy  # pylint: disable=import-outside-toplevel

    if path:
        bpy.ops.wm.save_as_mainfile(filepath=path)
    else:
        bpy.ops.wm.save_mainfile()


def require_object(name, obj_type=None):
    """Fetch an object by name or raise a ScriptError naming what exists."""
    import bpy  # pylint: disable=import-outside-toplevel

    obj = bpy.data.objects.get(name) if name else None
    if obj is None:
        names = sorted(o.name for o in bpy.data.objects)
        shown = ", ".join(names[:25]) + (" ..." if len(names) > 25 else "")
        raise ScriptError(f"Object '{name}' not found. Objects in scene: {shown or '(none)'}")
    if obj_type and obj.type != obj_type:
        raise ScriptError(f"Object '{name}' is a {obj.type}, expected {obj_type}")
    return obj


def rgba(value, default=None):
    """Accept an RGB or RGBA sequence and return a 4-tuple."""
    color = [float(c) for c in (value or default)]
    if len(color) == 3:
        color.append(1.0)
    if len(color) != 4:
        raise ScriptError(f"Colors need 3 or 4 components, got {len(color)}")
    return tuple(color)


def safe_file_part(name):
    """Turn a datablock name into a single safe file-name component.

    Blender names may contain ``/``, ``..``, ``#`` (frame padding) and ``{}``
    (path templates), all of which are significant in Blender file paths.
    Names that had to be altered get a short hash, so "Tank A" and "Tank_A"
    stay distinct.
    """
    safe = re.sub(r"[^A-Za-z0-9_-]", "_", name)
    if safe != name:
        safe += "_" + hashlib.sha256(name.encode("utf-8")).hexdigest()[:8]
    return safe


def fluid_cache_root():
    """Blend-file relative directory holding the fluid caches of this project."""
    import bpy  # pylint: disable=import-outside-toplevel

    return f"//fluid_cache/{safe_file_part(Path(bpy.data.filepath).stem)}"


def fluid_cache_directory(obj):
    """Blend-file relative cache directory of the fluid domain ``obj``."""
    return f"{fluid_cache_root()}/{safe_file_part(obj.name)}"


def set_fluid_cache(obj, domain_settings):
    """Give a fluid domain its own cache directory and a bakeable cache type.

    Blender derives the default directory from a per-process counter, so the
    first domain made by every headless run gets the same name and projects
    overwrite each other's bakes. The default REPLAY type only fills the cache
    during playback: baking it writes a single frame.
    """
    domain_settings.cache_directory = fluid_cache_directory(obj)
    domain_settings.cache_type = "ALL"


def add_smoke_material(domain, fire):
    """Give a gas domain a volume material; without one it renders as a solid box."""
    import bpy  # pylint: disable=import-outside-toplevel

    mat = bpy.data.materials.new(f"{domain.name} Material")
    mat.use_nodes = True
    nodes = mat.node_tree.nodes
    nodes.clear()
    output = nodes.new("ShaderNodeOutputMaterial")
    output.location = (400, 0)
    volume = nodes.new("ShaderNodeVolumePrincipled")
    volume.inputs["Density"].default_value = 5.0
    if fire:
        volume.inputs["Blackbody Intensity"].default_value = 1.0
    mat.node_tree.links.new(volume.outputs["Volume"], output.inputs["Volume"])
    domain.data.materials.append(mat)
    return mat


def project_operation(func):
    """Wrap ``func(args) -> dict`` so it runs against ``args["project"]``.

    The project is opened first and saved afterwards; nothing is saved when
    the function raises.
    """

    def wrapper(args, _job_id):
        open_project(args.get("project"))
        result = func(args)
        save_project()
        return result

    wrapper.__name__ = func.__name__
    wrapper.__doc__ = func.__doc__
    return wrapper


def _die_with_server():
    """Ask Linux to kill this process if the MCP server that started it dies.

    The server kills Blender on timeout and cancellation, but it cannot do so
    when it is itself killed; without this a long render would keep running.
    """
    parent = os.environ.get("BLENDER_MCP_SERVER_PID")
    if not sys.platform.startswith("linux") or parent != str(os.getppid()):
        return
    import ctypes  # pylint: disable=import-outside-toplevel
    import signal  # pylint: disable=import-outside-toplevel

    pr_set_pdeathsig = 1
    ctypes.CDLL(None).prctl(pr_set_pdeathsig, signal.SIGKILL)


def run(operations):
    """Parse CLI args, dispatch ``args["operation"]`` and emit the result.

    ``operations`` maps operation names to ``fn(args, job_id)``, which returns
    a result dict or raises (:class:`ScriptError` for user-facing messages).
    Exits with status 0 on success and 1 on failure.
    """
    try:
        _die_with_server()
        args, job_id = parse_cli()
        tracked = _track_settings(args)
        operation = args.get("operation")
        func = operations.get(operation)
        if func is None:
            raise ScriptError(f"Unknown operation '{operation}'. Supported: {', '.join(sorted(operations))}")
        result = {"success": True, **func(args, job_id)}
        ignored = [f"{label}{key}" for label, group in tracked for key in group if key not in group.used]
        if ignored:
            result["ignored_settings"] = ignored
    except ScriptError as exc:
        result = {"success": False, "error": str(exc)}
    except Exception as exc:  # noqa: BLE001 - report every failure to the server
        traceback.print_exc(file=sys.stderr)
        result = {"success": False, "error": f"{type(exc).__name__}: {str(exc).strip()}"}

    emit(result)
    sys.exit(0 if result["success"] else 1)
