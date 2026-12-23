#!/usr/bin/env python3
"""Blender world environment setup script."""

import math
import os
from pathlib import Path
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from mcp_common import (  # noqa: E402  pylint: disable=wrong-import-position
    ScriptError,
    project_operation,
    rgba,
    run,
)


def setup_world_environment(args):  # noqa: C901
    """Setup world environment lighting and atmosphere."""
    environment_type = args.get("environment_type", "SKY_TEXTURE")
    settings = args.get("settings") or {}
    if environment_type not in ("HDRI", "SKY_TEXTURE", "GRADIENT", "COLOR", "VOLUMETRIC"):
        raise ScriptError(f"Unknown environment type '{environment_type}'")
    hdri_path = settings.get("hdri_path")
    if environment_type == "HDRI" and not (hdri_path and Path(hdri_path).is_file()):
        raise ScriptError(f"HDRI file not found: {hdri_path} (settings.hdri_path is required)")

    scene = bpy.context.scene
    world = scene.world
    if world is None:
        world = bpy.data.worlds.new("World")
        scene.world = world

    world.use_nodes = True
    nodes = world.node_tree.nodes
    links = world.node_tree.links

    # Clear existing nodes
    nodes.clear()

    # Create output node
    node_output = nodes.new(type="ShaderNodeOutputWorld")
    node_output.location = (300, 0)

    strength = settings.get("strength", 1.0)

    if environment_type == "HDRI":
        # HDRI environment
        hdri_path = settings.get("hdri_path")

        node_bg = nodes.new(type="ShaderNodeBackground")
        node_bg.location = (0, 0)
        node_bg.inputs["Strength"].default_value = strength

        node_env = nodes.new(type="ShaderNodeTexEnvironment")
        node_env.location = (-300, 0)

        node_env.image = bpy.data.images.load(hdri_path, check_existing=True)

        # Add mapping for rotation
        rotation = settings.get("rotation", [0, 0, 0])
        if any(r != 0 for r in rotation):
            node_mapping = nodes.new(type="ShaderNodeMapping")
            node_mapping.location = (-500, 0)
            node_mapping.inputs["Rotation"].default_value = rotation

            node_coord = nodes.new(type="ShaderNodeTexCoord")
            node_coord.location = (-700, 0)

            links.new(node_coord.outputs["Generated"], node_mapping.inputs["Vector"])
            links.new(node_mapping.outputs["Vector"], node_env.inputs["Vector"])

        links.new(node_env.outputs["Color"], node_bg.inputs["Color"])
        links.new(node_bg.outputs["Background"], node_output.inputs["Surface"])

    elif environment_type == "SKY_TEXTURE":
        # Procedural sky texture
        node_bg = nodes.new(type="ShaderNodeBackground")
        node_bg.location = (0, 0)
        node_bg.inputs["Strength"].default_value = strength

        node_sky = nodes.new(type="ShaderNodeTexSky")
        node_sky.location = (-300, 0)
        node_sky.sky_type = str(settings.get("sky_type", "NISHITA")).upper()
        sun_direction = Vector(settings.get("sun_direction", [0, 0, 1]))
        if sun_direction.length == 0:
            raise ScriptError("settings.sun_direction must not be [0, 0, 0]")
        sun_direction.normalize()
        turbidity = settings.get("turbidity", 2.2)
        if node_sky.sky_type == "NISHITA":
            node_sky.sun_elevation = math.asin(max(-1.0, min(1.0, sun_direction.z)))
            # Blender measures the rotation clockwise from +Y.
            node_sky.sun_rotation = math.atan2(sun_direction.x, sun_direction.y)
            node_sky.air_density = turbidity
        else:  # PREETHAM, HOSEK_WILKIE
            node_sky.sun_direction = sun_direction
            node_sky.turbidity = turbidity
            if node_sky.sky_type == "HOSEK_WILKIE":
                node_sky.ground_albedo = settings.get("ground_albedo", 0.3)

        links.new(node_sky.outputs["Color"], node_bg.inputs["Color"])
        links.new(node_bg.outputs["Background"], node_output.inputs["Surface"])

    elif environment_type == "GRADIENT":
        # Gradient background
        node_bg = nodes.new(type="ShaderNodeBackground")
        node_bg.location = (0, 0)
        node_bg.inputs["Strength"].default_value = strength

        node_colorramp = nodes.new(type="ShaderNodeValToRGB")
        node_colorramp.location = (-300, 0)

        color_top = rgba(settings.get("color_top"), [0.5, 0.7, 1.0])
        color_bottom = rgba(settings.get("color_bottom"), [0.2, 0.2, 0.3])

        node_colorramp.color_ramp.elements[0].color = color_bottom
        node_colorramp.color_ramp.elements[1].color = color_top

        # Z gradient
        node_separate = nodes.new(type="ShaderNodeSeparateXYZ")
        node_separate.location = (-500, 0)

        node_coord = nodes.new(type="ShaderNodeTexCoord")
        node_coord.location = (-700, 0)

        links.new(node_coord.outputs["Generated"], node_separate.inputs["Vector"])
        links.new(node_separate.outputs["Z"], node_colorramp.inputs["Fac"])
        links.new(node_colorramp.outputs["Color"], node_bg.inputs["Color"])
        links.new(node_bg.outputs["Background"], node_output.inputs["Surface"])

    elif environment_type == "COLOR":
        # Solid color background
        node_bg = nodes.new(type="ShaderNodeBackground")
        node_bg.location = (0, 0)
        node_bg.inputs["Strength"].default_value = strength

        color = rgba(settings.get("color"), [0.5, 0.5, 0.5])
        node_bg.inputs["Color"].default_value = color

        links.new(node_bg.outputs["Background"], node_output.inputs["Surface"])

    elif environment_type == "VOLUMETRIC":
        # Volumetric fog/atmosphere
        node_bg = nodes.new(type="ShaderNodeBackground")
        node_bg.location = (0, 0)
        node_bg.inputs["Strength"].default_value = strength
        node_bg.inputs["Color"].default_value = (0.5, 0.6, 0.8, 1.0)

        # Add volume scatter
        node_volume = nodes.new(type="ShaderNodeVolumeScatter")
        node_volume.location = (0, -200)
        node_volume.inputs["Density"].default_value = settings.get("volume_density", 0.1)
        node_volume.inputs["Anisotropy"].default_value = settings.get("volume_anisotropy", 0.0)

        links.new(node_bg.outputs["Background"], node_output.inputs["Surface"])
        links.new(node_volume.outputs["Volume"], node_output.inputs["Volume"])

    return {"success": True, "environment_type": environment_type, "world": world.name}


def main():
    """Dispatch the requested operation (see mcp_common.run)."""
    run({"setup_world_environment": project_operation(setup_world_environment)})


if __name__ == "__main__":
    main()
