#!/usr/bin/env python3
"""Blender advanced object operations.

Covers constraints, armatures, text objects, object relations, and advanced primitives.
"""

import os
import sys

import bpy
from mathutils import Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from mcp_common import (  # noqa: E402  pylint: disable=wrong-import-position
    ScriptError,
    project_operation,
    require_object,
    run,
)


def add_constraint(args):  # noqa: C901
    """Add constraint to an object.

    Parameters:
        project: Blender project file path
        object_name: Object to add constraint to
        constraint_type: Type of constraint (TRACK_TO, COPY_LOCATION, COPY_ROTATION,
                        COPY_SCALE, LIMIT_LOCATION, LIMIT_ROTATION, LIMIT_SCALE,
                        FOLLOW_PATH, CLAMP_TO, CHILD_OF, FLOOR, DAMPED_TRACK)
        target_object: Target object for constraint (if applicable)
        settings: Constraint-specific settings dict
    """
    object_name = args.get("object_name")
    constraint_type = args.get("constraint_type", "TRACK_TO")
    target_name = args.get("target_object")
    settings = args.get("settings", {})

    obj = require_object(object_name)
    target = require_object(target_name) if target_name else None
    if target == obj:
        raise ScriptError(f"'{object_name}' cannot be its own constraint target")
    if constraint_type == "FOLLOW_PATH" and (target is None or target.type != "CURVE"):
        raise ScriptError("FOLLOW_PATH needs a curve object as target_object")

    constraint = obj.constraints.new(type=constraint_type)
    if target and hasattr(constraint, "target"):
        constraint.target = target

    # Apply common settings
    if "name" in settings:
        constraint.name = settings["name"]
    if "influence" in settings:
        constraint.influence = settings["influence"]

    # Type-specific settings
    if constraint_type == "TRACK_TO":
        constraint.track_axis = settings.get("track_axis", "TRACK_NEGATIVE_Z")
        constraint.up_axis = settings.get("up_axis", "UP_Y")

    elif constraint_type == "COPY_LOCATION":
        constraint.use_x = settings.get("use_x", True)
        constraint.use_y = settings.get("use_y", True)
        constraint.use_z = settings.get("use_z", True)
        constraint.use_offset = settings.get("use_offset", False)

    elif constraint_type == "COPY_ROTATION":
        constraint.use_x = settings.get("use_x", True)
        constraint.use_y = settings.get("use_y", True)
        constraint.use_z = settings.get("use_z", True)
        constraint.mix_mode = settings.get("mix_mode", "REPLACE")

    elif constraint_type == "COPY_SCALE":
        constraint.use_x = settings.get("use_x", True)
        constraint.use_y = settings.get("use_y", True)
        constraint.use_z = settings.get("use_z", True)

    elif constraint_type == "LIMIT_ROTATION":
        # Rotation limits have one switch per axis instead of one per bound.
        for axis in ("x", "y", "z"):
            bounds = [key for key in (f"min_{axis}", f"max_{axis}") if key in settings]
            for key in bounds:
                setattr(constraint, key, settings[key])
            switches = [settings[k] for k in (f"use_limit_{axis}", f"use_min_{axis}", f"use_max_{axis}") if k in settings]
            setattr(constraint, f"use_limit_{axis}", any(switches) if switches else bool(bounds))

    elif constraint_type in ("LIMIT_LOCATION", "LIMIT_SCALE"):
        for axis in ("x", "y", "z"):
            for bound in ("min", "max"):
                key = f"{bound}_{axis}"
                if key in settings:
                    setattr(constraint, key, settings[key])
                # A bound has no effect until it is switched on.
                setattr(constraint, f"use_{key}", settings.get(f"use_{key}", key in settings))

    elif constraint_type == "FOLLOW_PATH":
        constraint.use_curve_follow = settings.get("use_curve_follow", True)
        constraint.forward_axis = settings.get("forward_axis", "FORWARD_Y")
        constraint.up_axis = settings.get("up_axis", "UP_Z")
        if "offset" in settings:
            constraint.offset = settings["offset"]

    elif constraint_type == "DAMPED_TRACK":
        constraint.track_axis = settings.get("track_axis", "TRACK_Y")

    elif constraint_type == "FLOOR":
        constraint.use_rotation = settings.get("use_rotation", False)
        if "offset" in settings:
            constraint.offset = settings["offset"]

    return {
        "success": True,
        "object": object_name,
        "constraint": constraint.name,
        "type": constraint_type,
    }


def create_armature(args):
    """Create an armature with bones.

    Parameters:
        project: Blender project file path
        name: Armature name (default: Armature)
        location: World location [x, y, z]
        bones: List of bone definitions:
            - name: Bone name
            - head: Head position [x, y, z] in armature space
            - tail: Tail position [x, y, z] in armature space
            - parent: Parent bone name (optional)
            - connected: Connect to parent (default: False)
            - roll: Bone roll in radians (default: 0)
    """
    name = args.get("name", "Armature")
    location = args.get("location", [0, 0, 0])
    bones_data = args.get("bones", [])

    # Create armature data
    armature_data = bpy.data.armatures.new(name)
    armature_obj = bpy.data.objects.new(name, armature_data)
    armature_obj.location = location

    # Link to scene
    bpy.context.collection.objects.link(armature_obj)
    bpy.context.view_layer.objects.active = armature_obj
    armature_obj.select_set(True)

    # Enter edit mode to add bones
    bpy.ops.object.mode_set(mode="EDIT")

    bone_refs = {}
    for bone_data in bones_data:
        bone_name = bone_data.get("name", "Bone")
        head = bone_data.get("head", [0, 0, 0])
        tail = bone_data.get("tail", [0, 0, 1])
        parent_name = bone_data.get("parent")
        connected = bone_data.get("connected", False)
        roll = bone_data.get("roll", 0)

        # Create bone
        bone = armature_data.edit_bones.new(bone_name)
        bone.head = head
        bone.tail = tail
        bone.roll = roll

        # Set parent
        if parent_name and parent_name in bone_refs:
            bone.parent = bone_refs[parent_name]
            bone.use_connect = connected

        bone_refs[bone_name] = bone

    # Return to object mode
    bpy.ops.object.mode_set(mode="OBJECT")

    return {
        "success": True,
        "armature": armature_obj.name,
        "bone_count": len(bones_data),
        "bones": list(bone_refs.keys()),
    }


def parent_objects(args):
    """Set parent-child relationships between objects.

    Parameters:
        project: Blender project file path
        parent_name: Name of parent object
        children: List of child object names
        keep_transform: Keep world transform (default: True)
        parent_type: OBJECT, ARMATURE, BONE, VERTEX, etc. (default: OBJECT)
        bone_name: Bone name if parent_type is BONE
    """
    parent_name = args.get("parent_name")
    children = args.get("children", [])
    keep_transform = args.get("keep_transform", True)
    parent_type = args.get("parent_type", "OBJECT")
    bone_name = args.get("bone_name")

    parent = require_object(parent_name)
    if parent_type == "BONE" and not bone_name:
        raise ScriptError("bone_name is required when parent_type is BONE")
    if parent_type in ("ARMATURE", "BONE") and parent.type != "ARMATURE":
        raise ScriptError(f"parent_type {parent_type} needs an armature; '{parent_name}' is a {parent.type}")
    if parent_type == "BONE" and bone_name not in parent.data.bones:
        raise ScriptError(f"'{parent_name}' has no bone named '{bone_name}'")

    ancestors = {parent.name}
    ancestor = parent.parent
    while ancestor is not None:
        ancestors.add(ancestor.name)
        ancestor = ancestor.parent
    loops = [name for name in children if name in ancestors]
    if loops:
        raise ScriptError(f"Parenting {loops} to '{parent_name}' would create a loop")

    parented = []
    missing = []
    for child_name in children:
        child = bpy.data.objects.get(child_name)
        if not child:
            missing.append(child_name)
            continue

        world = child.matrix_world.copy()
        child.parent = parent
        child.parent_type = parent_type
        if parent_type == "BONE":
            child.parent_bone = bone_name
        child.matrix_parent_inverse = Matrix.Identity(4)
        if keep_transform:
            # Measure the space the parent imposes (for bones that includes the
            # bone's own matrix and length), then cancel it out.
            bpy.context.view_layer.update()
            local = child.matrix_basis.inverted_safe()
            parent_space = child.matrix_world @ local
            child.matrix_parent_inverse = parent_space.inverted_safe() @ world @ local
        parented.append(child_name)

    if not parented:
        raise ScriptError(f"none of the children {children} exist")
    return {"success": True, "parent": parent_name, "children_parented": parented, "not_found": missing}


def join_objects(args):
    """Join multiple mesh objects into one.

    Parameters:
        project: Blender project file path
        object_names: List of object names to join
        target_name: Name of target object (will contain joined result)
    """
    object_names = args.get("object_names", [])
    target_name = args.get("target_name")

    target = require_object(target_name, "MESH")
    objects = {name: require_object(name, "MESH") for name in [target_name, *object_names]}
    if len(objects) < 2:
        raise ScriptError("Need at least 2 different objects to join")

    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects.values():
        obj.select_set(True)
    bpy.context.view_layer.objects.active = target
    if "FINISHED" not in bpy.ops.object.join():
        raise ScriptError(f"Blender could not join {sorted(objects)}")

    return {"success": True, "result": target_name, "objects_joined": len(objects)}


def create_text_object(args):
    """Create a 3D text object.

    Parameters:
        project: Blender project file path
        text: Text content
        name: Object name (default: Text)
        location: World location [x, y, z]
        rotation: Euler rotation [x, y, z] in radians
        size: Text size (default: 1.0)
        extrude: Extrusion depth (default: 0.0)
        bevel_depth: Bevel depth (default: 0.0)
        bevel_resolution: Bevel resolution (default: 0)
        align_x: CENTER, LEFT, RIGHT, JUSTIFY, FLUSH (default: LEFT)
        align_y: TOP, CENTER, BOTTOM (default: TOP)
        font_path: Path to font file (optional)
    """
    text = args.get("text", "Text")
    name = args.get("name", "Text")
    location = args.get("location", [0, 0, 0])
    rotation = args.get("rotation", [0, 0, 0])
    size = args.get("size", 1.0)
    extrude = args.get("extrude", 0.0)
    bevel_depth = args.get("bevel_depth", 0.0)
    bevel_resolution = args.get("bevel_resolution", 0)
    align_x = args.get("align_x", "LEFT")
    align_y = args.get("align_y", "TOP")
    font_path = args.get("font_path")

    # Create text curve
    text_data = bpy.data.curves.new(name=name, type="FONT")
    text_data.body = text
    text_data.size = size
    text_data.extrude = extrude
    text_data.bevel_depth = bevel_depth
    text_data.bevel_resolution = bevel_resolution
    text_data.align_x = align_x
    text_data.align_y = align_y

    if font_path:
        try:
            text_data.font = bpy.data.fonts.load(font_path)
        except RuntimeError as exc:
            raise ScriptError(f"Could not load font {os.path.basename(font_path)}: {str(exc).strip()}") from exc

    text_obj = bpy.data.objects.new(name, text_data)
    text_obj.location = location
    text_obj.rotation_euler = rotation
    bpy.context.collection.objects.link(text_obj)

    return {"success": True, "object": text_obj.name, "text": text[:50] + "..." if len(text) > 50 else text}


def add_advanced_primitives(args):  # noqa: C901
    """Add advanced primitive objects.

    Supports additional primitives not in the basic add_primitives:
    - grid: 2D grid mesh
    - circle: Circle curve or mesh
    - ico_sphere: Icosphere
    - empty: Empty object (various types)
    - bezier_curve: Bezier curve
    - nurbs_curve: NURBS curve
    - metaball: Metaball object

    Parameters:
        project: Blender project file path
        objects: List of object definitions with:
            - type: grid, circle, ico_sphere, empty, bezier_curve, nurbs_curve, metaball
            - name: Object name
            - location: [x, y, z]
            - rotation: [x, y, z] in radians
            - scale: [x, y, z]
            - Additional type-specific parameters
    """
    objects = args.get("objects", [])
    created = []

    for obj_data in objects:
        obj_type = obj_data.get("type")
        name = obj_data.get("name", obj_type.capitalize())
        location = obj_data.get("location", [0, 0, 0])
        rotation = obj_data.get("rotation", [0, 0, 0])
        scale = obj_data.get("scale", [1, 1, 1])

        if obj_type == "grid":
            x_subdivisions = obj_data.get("x_subdivisions", 10)
            y_subdivisions = obj_data.get("y_subdivisions", 10)
            size = obj_data.get("size", 2.0)
            bpy.ops.mesh.primitive_grid_add(
                x_subdivisions=x_subdivisions,
                y_subdivisions=y_subdivisions,
                size=size,
                location=location,
            )

        elif obj_type == "circle":
            vertices = obj_data.get("vertices", 32)
            radius = obj_data.get("radius", 1.0)
            fill_type = obj_data.get("fill_type", "NOTHING")  # NOTHING, NGON, TRIFAN
            bpy.ops.mesh.primitive_circle_add(
                vertices=vertices,
                radius=radius,
                fill_type=fill_type,
                location=location,
            )

        elif obj_type == "ico_sphere":
            subdivisions = obj_data.get("subdivisions", 2)
            radius = obj_data.get("radius", 1.0)
            bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=subdivisions, radius=radius, location=location)

        elif obj_type == "empty":
            empty_type = obj_data.get(
                "empty_type", "PLAIN_AXES"
            )  # PLAIN_AXES, ARROWS, SINGLE_ARROW, CIRCLE, CUBE, SPHERE, IMAGE
            display_size = obj_data.get("display_size", 1.0)
            bpy.ops.object.empty_add(type=empty_type, location=location)
            bpy.context.active_object.empty_display_size = display_size

        elif obj_type == "bezier_curve":
            bpy.ops.curve.primitive_bezier_curve_add(radius=obj_data.get("radius", 1.0), location=location)

        elif obj_type == "nurbs_curve":
            bpy.ops.curve.primitive_nurbs_curve_add(radius=obj_data.get("radius", 1.0), location=location)

        elif obj_type == "nurbs_circle":
            bpy.ops.curve.primitive_nurbs_circle_add(radius=obj_data.get("radius", 1.0), location=location)

        elif obj_type == "metaball":
            metaball_type = obj_data.get("metaball_type", "BALL")  # BALL, CAPSULE, PLANE, ELLIPSOID, CUBE
            bpy.ops.object.metaball_add(type=metaball_type, radius=obj_data.get("radius", 2.0), location=location)

        else:
            raise ScriptError(f"Unknown primitive type '{obj_type}'")

        # Configure created object
        obj = bpy.context.active_object
        obj.name = name
        obj.rotation_euler = rotation
        obj.scale = scale
        created.append(obj.name)

    return {"success": True, "objects_created": created}


def main():
    """Dispatch the requested operation (see mcp_common.run)."""
    run(
        {
            "add_constraint": project_operation(add_constraint),
            "create_armature": project_operation(create_armature),
            "parent_objects": project_operation(parent_objects),
            "join_objects": project_operation(join_objects),
            "create_text_object": project_operation(create_text_object),
            "add_advanced_primitives": project_operation(add_advanced_primitives),
        }
    )


if __name__ == "__main__":
    main()
