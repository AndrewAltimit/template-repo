#!/usr/bin/env python3
"""Modifier tools for Blender objects."""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from mcp_common import (  # noqa: E402  pylint: disable=wrong-import-position
    ScriptError,
    project_operation,
    require_object,
    run,
)


def add_modifier(args):  # noqa: C901
    """Add modifier to an object."""
    object_name = args["object_name"]
    modifier_type = args["modifier_type"]
    settings = args.get("settings", {})

    obj = require_object(object_name, "MESH")

    # Add the modifier
    modifier_name = f"{modifier_type}_{len(obj.modifiers)}"

    if modifier_type == "SUBSURF":
        mod = obj.modifiers.new(name=modifier_name, type="SUBSURF")
        mod.levels = settings.get("levels", 2)
        mod.render_levels = settings.get("render_levels", 3)
        mod.subdivision_type = settings.get("subdivision_type", "CATMULL_CLARK")

    elif modifier_type == "ARRAY":
        mod = obj.modifiers.new(name=modifier_name, type="ARRAY")
        mod.count = settings.get("count", 3)
        relative_offset = settings.get("relative_offset", [1, 0, 0])
        mod.relative_offset_displace[0] = relative_offset[0]
        mod.relative_offset_displace[1] = relative_offset[1]
        mod.relative_offset_displace[2] = relative_offset[2]
        mod.use_relative_offset = True

    elif modifier_type == "MIRROR":
        mod = obj.modifiers.new(name=modifier_name, type="MIRROR")
        use_axis = settings.get("use_axis", [True, False, False])
        mod.use_axis[0] = use_axis[0]  # X
        mod.use_axis[1] = use_axis[1]  # Y
        mod.use_axis[2] = use_axis[2]  # Z
        mod.use_bisect_axis[0] = settings.get("use_bisect", [False, False, False])[0]
        mod.use_bisect_axis[1] = settings.get("use_bisect", [False, False, False])[1]
        mod.use_bisect_axis[2] = settings.get("use_bisect", [False, False, False])[2]

    elif modifier_type == "SOLIDIFY":
        mod = obj.modifiers.new(name=modifier_name, type="SOLIDIFY")
        mod.thickness = settings.get("thickness", 0.1)
        mod.offset = settings.get("offset", 0.0)
        mod.use_even_offset = settings.get("use_even_offset", True)

    elif modifier_type == "BEVEL":
        mod = obj.modifiers.new(name=modifier_name, type="BEVEL")
        mod.width = settings.get("width", 0.1)
        mod.segments = settings.get("segments", 2)
        mod.limit_method = settings.get("limit_method", "ANGLE")
        mod.angle_limit = settings.get("angle_limit", 0.523599)  # 30 degrees

    elif modifier_type == "DECIMATE":
        mod = obj.modifiers.new(name=modifier_name, type="DECIMATE")
        mod.decimate_type = settings.get("decimate_type", "COLLAPSE")
        if mod.decimate_type == "COLLAPSE":
            mod.ratio = settings.get("ratio", 0.5)
        elif mod.decimate_type == "UNSUBDIV":
            mod.iterations = settings.get("iterations", 2)
        else:  # DISSOLVE
            mod.angle_limit = settings.get("angle_limit", 0.0872665)  # 5 degrees

    elif modifier_type == "REMESH":
        mod = obj.modifiers.new(name=modifier_name, type="REMESH")
        mod.mode = settings.get("mode", "VOXEL")
        if mod.mode == "VOXEL":
            mod.voxel_size = settings.get("voxel_size", 0.1)
            mod.adaptivity = settings.get("adaptivity", 0.0)
        else:  # BLOCKS, SMOOTH, SHARP
            mod.octree_depth = settings.get("octree_depth", 4)

    elif modifier_type == "SMOOTH":
        mod = obj.modifiers.new(name=modifier_name, type="SMOOTH")
        mod.factor = settings.get("factor", 0.5)
        mod.iterations = settings.get("iterations", 2)

    elif modifier_type == "WAVE":
        mod = obj.modifiers.new(name=modifier_name, type="WAVE")
        mod.height = settings.get("height", 1.0)
        mod.width = settings.get("width_wave", 1.0)
        mod.speed = settings.get("speed", 1.0)
        mod.time_offset = settings.get("offset", 0.0)

    elif modifier_type == "DISPLACE":
        mod = obj.modifiers.new(name=modifier_name, type="DISPLACE")
        mod.strength = settings.get("strength", 1.0)
        mod.mid_level = settings.get("mid_level", 0.5)

    else:
        raise ScriptError(f"Unsupported modifier type: {modifier_type}")

    return {"success": True, "modifier": mod.name}


def main():
    """Dispatch the requested operation (see mcp_common.run)."""
    run({"add_modifier": project_operation(add_modifier)})


if __name__ == "__main__":
    main()
