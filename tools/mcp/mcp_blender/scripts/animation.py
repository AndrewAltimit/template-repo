#!/usr/bin/env python3
"""Blender animation script."""

import os
import sys

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from mcp_common import (  # noqa: E402  pylint: disable=wrong-import-position
    ScriptError,
    open_project,
    require_object,
    run,
    save_project,
)


def create_animation(args, _job_id):
    """Replace an object's animation with the given transform keyframes."""
    open_project(args.get("project"))
    object_name = args.get("object_name")
    keyframes = args.get("keyframes") or []
    interpolation = str(args.get("interpolation", "BEZIER")).upper()
    if interpolation not in ("LINEAR", "BEZIER", "CONSTANT"):
        raise ScriptError(f"Unknown interpolation '{interpolation}' (LINEAR, BEZIER, CONSTANT)")
    if not keyframes:
        raise ScriptError("At least one keyframe is required")

    obj = require_object(object_name)
    obj.animation_data_clear()
    if any("rotation" in kf for kf in keyframes) and obj.rotation_mode in ("QUATERNION", "AXIS_ANGLE"):
        # glTF imports use quaternions, where Euler keyframes have no effect.
        obj.rotation_mode = "XYZ"

    keyed = 0
    frames = []
    for kf in keyframes:
        frame = kf.get("frame")
        if frame is None:
            raise ScriptError(f"Keyframe without a frame number: {kf}")
        wrote = False
        if "location" in kf:
            obj.location = kf["location"]
            obj.keyframe_insert(data_path="location", frame=frame)
            wrote = True
        if "rotation" in kf:
            obj.rotation_euler = kf["rotation"]
            obj.keyframe_insert(data_path="rotation_euler", frame=frame)
            wrote = True
        if "scale" in kf:
            obj.scale = kf["scale"]
            obj.keyframe_insert(data_path="scale", frame=frame)
            wrote = True
        if not wrote:
            raise ScriptError(f"Keyframe at frame {frame} sets none of location/rotation/scale")
        keyed += 1
        frames.append(frame)

    if obj.animation_data and obj.animation_data.action:
        for fcurve in _action_fcurves(obj.animation_data.action):
            for point in fcurve.keyframe_points:
                point.interpolation = interpolation

    scene = bpy.context.scene
    if max(frames) > scene.frame_end:
        scene.frame_end = int(max(frames))
    save_project()
    return {"success": True, "object": obj.name, "keyframes": keyed, "frame_range": [min(frames), max(frames)]}


def _action_fcurves(action):
    """All F-curves of an action, across legacy and slotted (4.4+) layouts."""
    curves = []
    layers = getattr(action, "layers", None)
    if layers:
        for layer in layers:
            for strip in layer.strips:
                for bag in getattr(strip, "channelbags", []):
                    curves.extend(bag.fcurves)
    if not curves and hasattr(action, "fcurves"):
        curves.extend(action.fcurves)
    return curves


def main():
    """Dispatch the requested operation (see mcp_common.run)."""
    run({"create_animation": create_animation})


if __name__ == "__main__":
    main()
