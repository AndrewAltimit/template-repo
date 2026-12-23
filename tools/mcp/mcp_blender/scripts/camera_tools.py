#!/usr/bin/env python3
"""Camera manipulation tools for Blender."""

import os
import sys

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from mcp_common import (  # noqa: E402  pylint: disable=wrong-import-position
    ScriptError,
    project_operation,
    require_object,
    run,
)


def setup_camera(args):
    """Create or update a camera and make it the scene's active camera.

    Accepts the flat MCP parameters (``sensor_width``, ``dof_enabled``,
    ``focus_distance``, ``aperture``) as well as the legacy nested
    ``depth_of_field`` dict.
    """
    camera_name = args.get("camera_name") or "Camera"
    location = args.get("location", [7, -7, 5])
    rotation = args.get("rotation", [1.1, 0, 0.785])
    focal_length = float(args.get("focal_length", 50))
    sensor_width = float(args.get("sensor_width", 36))
    dof = dict(args.get("depth_of_field") or {})
    if "dof_enabled" in args:
        dof["enabled"] = args["dof_enabled"]
    if "focus_distance" in args:
        dof["focus_distance"] = args["focus_distance"]
    if "aperture" in args:
        dof["f_stop"] = args["aperture"]
    focus_object = args.get("focus_object")

    camera_obj = bpy.data.objects.get(camera_name)
    if camera_obj is not None and camera_obj.type != "CAMERA":
        raise ScriptError(f"'{camera_name}' exists but is a {camera_obj.type}, not a camera")
    created = camera_obj is None
    if created:
        camera_data = bpy.data.cameras.new(name=camera_name)
        camera_obj = bpy.data.objects.new(camera_name, camera_data)
        bpy.context.scene.collection.objects.link(camera_obj)
    camera = camera_obj.data

    camera_obj.location = location
    if camera_obj.rotation_mode in ("QUATERNION", "AXIS_ANGLE"):
        camera_obj.rotation_mode = "XYZ"
    camera_obj.rotation_euler = rotation
    camera.lens = focal_length
    camera.sensor_fit = "HORIZONTAL"
    camera.sensor_width = sensor_width

    # Validated and stored even with dof off; cleared when omitted, because a
    # focus object left over from an earlier call would override focus_distance.
    camera.dof.focus_object = require_object(focus_object) if focus_object else None
    camera.dof.use_dof = bool(dof.get("enabled", False))
    camera.dof.focus_distance = float(dof.get("focus_distance", 10))
    camera.dof.aperture_fstop = float(dof.get("f_stop", 2.8))

    if args.get("set_active", True):
        bpy.context.scene.camera = camera_obj

    return {
        "success": True,
        "camera": camera_obj.name,
        "created": created,
        "active": bpy.context.scene.camera == camera_obj,
        "dof_enabled": camera.dof.use_dof,
    }


def add_camera_track(args):
    """Point a camera at a target object with a tracking constraint."""
    camera_name = args.get("camera_name") or (bpy.context.scene.camera.name if bpy.context.scene.camera else "Camera")
    target_object = args.get("target") or args.get("target_object")
    track_type = args.get("track_type", "TRACK_TO")
    if track_type not in ("TRACK_TO", "DAMPED_TRACK", "LOCKED_TRACK"):
        raise ScriptError(f"Unknown track_type '{track_type}'")

    camera_obj = require_object(camera_name, "CAMERA")
    target_obj = require_object(target_object)
    if target_obj == camera_obj:
        raise ScriptError("A camera cannot track itself")

    # Replace any existing tracking constraint so repeated calls do not stack.
    for constraint in list(camera_obj.constraints):
        if constraint.type in ("TRACK_TO", "DAMPED_TRACK", "LOCKED_TRACK"):
            camera_obj.constraints.remove(constraint)

    constraint = camera_obj.constraints.new(track_type)
    constraint.target = target_obj
    constraint.track_axis = "TRACK_NEGATIVE_Z"
    if track_type == "TRACK_TO":
        constraint.up_axis = "UP_Y"
    elif track_type == "LOCKED_TRACK":
        constraint.lock_axis = "LOCK_Y"

    return {"success": True, "camera": camera_obj.name, "target": target_obj.name, "constraint": track_type}


def main():
    """Dispatch the requested operation (see mcp_common.run)."""
    run(
        {
            "setup_camera": project_operation(setup_camera),
            "add_camera_track": project_operation(add_camera_track),
        }
    )


if __name__ == "__main__":
    main()
