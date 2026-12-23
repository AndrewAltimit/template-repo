#!/usr/bin/env python3
"""Blender geometry nodes script - Enhanced procedural generation."""

from math import pi
import os
import sys

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from mcp_common import (  # noqa: E402  pylint: disable=wrong-import-position
    ScriptError,
    project_operation,
    require_object,
    rgba,
    run,
)


def create_geometry_nodes(args):
    """Add a geometry-nodes modifier with one of the SETUPS to an object."""
    object_name = args.get("object_name")
    node_setup = args.get("node_setup")
    parameters = args.get("parameters") or {}
    setup_func = SETUPS.get(node_setup)
    if setup_func is None:
        raise ScriptError(f"Unknown node_setup '{node_setup}'. Available: {', '.join(sorted(SETUPS))}")

    obj = bpy.data.objects.get(object_name)
    created = obj is None
    if created:
        if node_setup in ("scatter", "noise_displace", "wave_deform"):
            bpy.ops.mesh.primitive_plane_add(size=10, location=(0, 0, 0))
        elif node_setup == "twist":
            bpy.ops.mesh.primitive_cylinder_add(vertices=32, radius=1, depth=4, location=(0, 0, 0))
        elif node_setup == "extrude":
            bpy.ops.mesh.primitive_plane_add(size=2, location=(0, 0, 0))
        else:
            bpy.ops.mesh.primitive_cube_add(size=2, location=(0, 0, 0))
        obj = bpy.context.active_object
        obj.name = object_name
    elif obj.type != "MESH":
        raise ScriptError(f"Geometry-node setups need a mesh; '{object_name}' is a {obj.type}")
    if node_setup == "scatter" and "count" in parameters and "density" not in parameters:
        parameters["density"] = parameters["count"] / (sum(poly.area for poly in obj.data.polygons) or 1.0)

    modifier = obj.modifiers.new(name="GeometryNodes", type="NODES")
    node_group = bpy.data.node_groups.new(name=f"{object_name}_geo", type="GeometryNodeTree")
    modifier.node_group = node_group
    node_group.interface.new_socket(name="Geometry", in_out="INPUT", socket_type="NodeSocketGeometry")
    node_group.interface.new_socket(name="Geometry", in_out="OUTPUT", socket_type="NodeSocketGeometry")

    nodes = node_group.nodes
    nodes.clear()
    input_node = nodes.new("NodeGroupInput")
    input_node.location = (-400, 0)
    output_node = nodes.new("NodeGroupOutput")
    output_node.location = (1000, 0)
    setup_func(nodes, node_group.links, input_node, output_node, parameters)

    if node_setup in ("crystal_scatter", "crystal_cluster") and parameters.get("apply_crystal_material", False):
        _set_output_material(node_group, output_node, create_crystal_material(obj, parameters))
    if node_setup in OUTPUT_ATTRIBUTES and parameters.get("apply_attribute_material", False):
        # Shade by the attribute this setup writes, not one it only reads.
        key, default = OUTPUT_ATTRIBUTES[node_setup]
        create_attribute_material(obj, parameters, parameters.get(key, default))

    return {
        "success": True,
        "object": obj.name,
        "object_created": created,
        "modifier": modifier.name,
        "node_group": node_group.name,
    }


def _set_output_material(node_group, output_node, material):
    """Assign ``material`` to generated geometry, which ignores the object's slots."""
    source = output_node.inputs[0].links[0].from_socket
    set_material = node_group.nodes.new("GeometryNodeSetMaterial")
    set_material.location = (output_node.location.x, -150)
    set_material.inputs["Material"].default_value = material
    node_group.links.new(source, set_material.inputs["Geometry"])
    node_group.links.new(set_material.outputs["Geometry"], output_node.inputs[0])


def _target_proximity(nodes, links, target_name, x):
    """Proximity to another object; returns the Geometry Proximity node."""
    object_info = nodes.new("GeometryNodeObjectInfo")
    object_info.location = (x - 200, -300)
    object_info.transform_space = "RELATIVE"
    proximity = nodes.new("GeometryNodeProximity")
    proximity.location = (x, -200)
    proximity.target_element = "FACES"
    geometry = object_info.outputs["Geometry"]

    if target_name:
        target = require_object(target_name)
        object_info.inputs["Object"].default_value = target
        if target.type == "CURVE" and not (target.data.bevel_depth or target.data.extrude or target.data.bevel_object):
            # A bare curve has no faces: measure to the curve itself.
            to_mesh = nodes.new("GeometryNodeCurveToMesh")
            to_mesh.location = (x - 100, -400)
            links.new(geometry, to_mesh.inputs["Curve"])
            geometry = to_mesh.outputs["Mesh"]
            proximity.target_element = "EDGES"
        elif target.type not in ("MESH", "CURVE", "FONT", "SURFACE"):
            raise ScriptError(f"target_object must be a mesh or curve; '{target_name}' is a {target.type}")
    links.new(geometry, proximity.inputs["Target"])
    return proximity


def _rotate_local(nodes, links, rotation, euler, location):
    """Apply an Euler offset in the local space of ``rotation``; returns the socket."""
    to_rotation = nodes.new("FunctionNodeEulerToRotation")
    to_rotation.location = location
    links.new(euler, to_rotation.inputs["Euler"])
    rotate = nodes.new("FunctionNodeRotateRotation")
    rotate.location = (location[0] + 150, location[1])
    rotate.rotation_space = "LOCAL"
    links.new(rotation, rotate.inputs["Rotation"])
    links.new(to_rotation.outputs["Rotation"], rotate.inputs["Rotate By"])
    return rotate.outputs["Rotation"]


def create_scatter_setup(nodes, links, input_node, output_node, parameters):
    """Create scatter/distribution node setup with enhanced options."""

    # "count" was already turned into a density for the surface at hand.
    density = parameters.get("density", 100)
    seed = parameters.get("seed", 0)
    scale_variance = parameters.get("scale_variance", 0.1)
    scale_base = parameters.get("scale_base", 1.0)
    use_random_rotation = parameters.get("random_rotation", True)
    align_to_normal = parameters.get("align_to_normal", False)
    instance_object = parameters.get("instance_object", None)

    # Distribute points on faces
    distribute = nodes.new("GeometryNodeDistributePointsOnFaces")
    distribute.location = (0, 0)
    distribute.distribute_method = str(parameters.get("method", "RANDOM")).upper()
    if distribute.distribute_method == "POISSON":
        distribute.inputs["Density Max"].default_value = density
        distribute.inputs["Distance Min"].default_value = parameters.get("min_distance", 0.1)
    else:
        distribute.inputs["Density"].default_value = density
    distribute.inputs["Seed"].default_value = seed

    # Instance on points
    instance = nodes.new("GeometryNodeInstanceOnPoints")
    instance.location = (400, 0)

    # Random scale
    random_scale = nodes.new("FunctionNodeRandomValue")
    random_scale.location = (200, -150)
    random_scale.data_type = "FLOAT_VECTOR"
    min_scale = scale_base * (1 - scale_variance)
    max_scale = scale_base * (1 + scale_variance)
    random_scale.inputs["Min"].default_value = (min_scale, min_scale, min_scale)
    random_scale.inputs["Max"].default_value = (max_scale, max_scale, max_scale)
    random_scale.inputs["Seed"].default_value = seed + 1

    # Connect geometry input to distribute
    links.new(input_node.outputs[0], distribute.inputs["Mesh"])
    links.new(distribute.outputs["Points"], instance.inputs["Points"])
    links.new(random_scale.outputs["Value"], instance.inputs["Scale"])

    rotation = distribute.outputs["Rotation"] if align_to_normal else None
    if use_random_rotation:
        # Spin around each instance's own Z axis.
        random_rot = nodes.new("FunctionNodeRandomValue")
        random_rot.location = (0, -300)
        random_rot.data_type = "FLOAT_VECTOR"
        random_rot.inputs["Min"].default_value = (0, 0, 0)
        random_rot.inputs["Max"].default_value = (0, 0, 2 * pi)
        random_rot.inputs["Seed"].default_value = seed + 2
        spin = random_rot.outputs["Value"]
        rotation = _rotate_local(nodes, links, rotation, spin, (200, -300)) if align_to_normal else spin
    if rotation is not None:
        links.new(rotation, instance.inputs["Rotation"])

    # Handle instance object
    if instance_object:
        obj_info = nodes.new("GeometryNodeObjectInfo")
        obj_info.location = (200, 200)
        obj_info.transform_space = "RELATIVE"
        obj_info.inputs["Object"].default_value = require_object(instance_object)
        links.new(obj_info.outputs["Geometry"], instance.inputs["Instance"])
    else:
        # Use a simple cube as default instance
        cube = nodes.new("GeometryNodeMeshCube")
        cube.location = (200, 200)
        cube.inputs["Size"].default_value = (0.1, 0.1, 0.1)
        links.new(cube.outputs["Mesh"], instance.inputs["Instance"])

    # Realize instances for final output
    realize = nodes.new("GeometryNodeRealizeInstances")
    realize.location = (600, 0)
    links.new(instance.outputs["Instances"], realize.inputs["Geometry"])
    links.new(realize.outputs["Geometry"], output_node.inputs[0])


def create_array_setup(nodes, links, input_node, output_node, parameters):
    """Create linear array node setup."""

    count = parameters.get("count", 10)
    offset_x = parameters.get("offset_x", 2.0)
    offset_y = parameters.get("offset_y", 0.0)
    offset_z = parameters.get("offset_z", 0.0)

    # Mesh line for linear array
    mesh_line = nodes.new("GeometryNodeMeshLine")
    mesh_line.location = (0, 0)
    mesh_line.mode = "OFFSET"
    mesh_line.inputs["Count"].default_value = count
    mesh_line.inputs["Offset"].default_value = (offset_x, offset_y, offset_z)

    # Instance on points
    instance = nodes.new("GeometryNodeInstanceOnPoints")
    instance.location = (200, 0)

    # Realize instances
    realize = nodes.new("GeometryNodeRealizeInstances")
    realize.location = (400, 0)

    # Connect nodes
    links.new(mesh_line.outputs["Mesh"], instance.inputs["Points"])
    links.new(input_node.outputs[0], instance.inputs["Instance"])
    links.new(instance.outputs["Instances"], realize.inputs["Geometry"])
    links.new(realize.outputs["Geometry"], output_node.inputs[0])


def create_grid_setup(nodes, links, input_node, output_node, parameters):
    """Create 2D/3D grid array setup."""

    count_x = parameters.get("count_x", 5)
    count_y = parameters.get("count_y", 5)
    count_z = parameters.get("count_z", 1)
    spacing_x = parameters.get("spacing_x", 2.0)
    spacing_y = parameters.get("spacing_y", 2.0)
    spacing_z = parameters.get("spacing_z", 2.0)

    if count_z > 1:
        # 3D grid using mesh grid + Z instances
        grid = nodes.new("GeometryNodeMeshGrid")
        grid.location = (0, 0)
        grid.inputs["Size X"].default_value = spacing_x * (count_x - 1)
        grid.inputs["Size Y"].default_value = spacing_y * (count_y - 1)
        grid.inputs["Vertices X"].default_value = count_x
        grid.inputs["Vertices Y"].default_value = count_y

        # Z duplication using mesh line
        z_line = nodes.new("GeometryNodeMeshLine")
        z_line.location = (0, -200)
        z_line.mode = "OFFSET"
        z_line.inputs["Count"].default_value = count_z
        z_line.inputs["Offset"].default_value = (0, 0, spacing_z)

        # Instance grid on Z points
        instance_z = nodes.new("GeometryNodeInstanceOnPoints")
        instance_z.location = (200, -100)
        links.new(z_line.outputs["Mesh"], instance_z.inputs["Points"])
        links.new(grid.outputs["Mesh"], instance_z.inputs["Instance"])

        # Instance input geometry on grid
        instance = nodes.new("GeometryNodeInstanceOnPoints")
        instance.location = (400, 0)
        links.new(instance_z.outputs["Instances"], instance.inputs["Points"])
        links.new(input_node.outputs[0], instance.inputs["Instance"])
    else:
        # 2D grid
        grid = nodes.new("GeometryNodeMeshGrid")
        grid.location = (0, 0)
        grid.inputs["Size X"].default_value = spacing_x * (count_x - 1)
        grid.inputs["Size Y"].default_value = spacing_y * (count_y - 1)
        grid.inputs["Vertices X"].default_value = count_x
        grid.inputs["Vertices Y"].default_value = count_y

        # Instance on grid points
        instance = nodes.new("GeometryNodeInstanceOnPoints")
        instance.location = (200, 0)
        links.new(grid.outputs["Mesh"], instance.inputs["Points"])
        links.new(input_node.outputs[0], instance.inputs["Instance"])

    # Realize instances
    realize = nodes.new("GeometryNodeRealizeInstances")
    realize.location = (600, 0)
    links.new(instance.outputs["Instances"], realize.inputs["Geometry"])
    links.new(realize.outputs["Geometry"], output_node.inputs[0])


def create_spiral_setup(nodes, links, _input_node, output_node, parameters):
    """Create spiral pattern geometry."""

    turns = parameters.get("turns", 3)
    points = parameters.get("points", 100)
    radius_start = parameters.get("radius_start", 0.5)
    radius_end = parameters.get("radius_end", 3.0)
    height = parameters.get("height", 2.0)
    profile_radius = parameters.get("profile_radius", 0.1)

    # Create spiral curve
    spiral = nodes.new("GeometryNodeCurveSpiral")
    spiral.location = (0, 0)
    spiral.inputs["Rotations"].default_value = turns
    spiral.inputs["Resolution"].default_value = points
    spiral.inputs["Start Radius"].default_value = radius_start
    spiral.inputs["End Radius"].default_value = radius_end
    spiral.inputs["Height"].default_value = height

    # Profile curve
    profile = nodes.new("GeometryNodeCurvePrimitiveCircle")
    profile.location = (0, -200)
    profile.inputs["Radius"].default_value = profile_radius

    # Curve to mesh
    curve_to_mesh = nodes.new("GeometryNodeCurveToMesh")
    curve_to_mesh.location = (200, 0)

    # Set shade smooth
    set_smooth = nodes.new("GeometryNodeSetShadeSmooth")
    set_smooth.location = (400, 0)

    # Connect nodes
    links.new(spiral.outputs["Curve"], curve_to_mesh.inputs["Curve"])
    links.new(profile.outputs["Curve"], curve_to_mesh.inputs["Profile Curve"])
    links.new(curve_to_mesh.outputs["Mesh"], set_smooth.inputs["Geometry"])
    links.new(set_smooth.outputs["Geometry"], output_node.inputs[0])


def create_curve_setup(nodes, links, _input_node, output_node, parameters):
    """Create curve-based geometry setup."""

    radius = parameters.get("radius", 5.0)
    profile_radius = parameters.get("profile_radius", 0.1)
    resolution = parameters.get("resolution", 32)

    # Curve primitive
    curve_circle = nodes.new("GeometryNodeCurvePrimitiveCircle")
    curve_circle.location = (0, 0)
    curve_circle.inputs["Radius"].default_value = radius
    curve_circle.inputs["Resolution"].default_value = resolution

    # Curve to mesh
    curve_to_mesh = nodes.new("GeometryNodeCurveToMesh")
    curve_to_mesh.location = (200, 0)

    # Profile curve
    profile = nodes.new("GeometryNodeCurvePrimitiveCircle")
    profile.location = (0, -200)
    profile.inputs["Radius"].default_value = profile_radius

    # Set shade smooth
    set_smooth = nodes.new("GeometryNodeSetShadeSmooth")
    set_smooth.location = (400, 0)

    # Connect nodes
    links.new(curve_circle.outputs["Curve"], curve_to_mesh.inputs["Curve"])
    links.new(profile.outputs["Curve"], curve_to_mesh.inputs["Profile Curve"])
    links.new(curve_to_mesh.outputs["Mesh"], set_smooth.inputs["Geometry"])
    links.new(set_smooth.outputs["Geometry"], output_node.inputs[0])


def create_wave_deform_setup(nodes, links, input_node, output_node, parameters):
    """Create wave deformation node setup."""

    amplitude = parameters.get("amplitude", 0.5)
    frequency = parameters.get("frequency", 2.0)
    phase = parameters.get("phase", 0.0)
    axis = parameters.get("axis", "Z")  # Which axis to displace along
    wave_axis = parameters.get("wave_axis", "X")  # Which axis drives the wave

    # Subdivide for smoother deformation
    subdivide = nodes.new("GeometryNodeSubdivideMesh")
    subdivide.location = (0, 0)
    subdivide.inputs["Level"].default_value = parameters.get("subdivisions", 3)

    # Position node
    position = nodes.new("GeometryNodeInputPosition")
    position.location = (0, -200)

    # Separate XYZ to get wave driver
    separate = nodes.new("ShaderNodeSeparateXYZ")
    separate.location = (150, -200)
    links.new(position.outputs["Position"], separate.inputs["Vector"])

    # Math: multiply by frequency
    multiply_freq = nodes.new("ShaderNodeMath")
    multiply_freq.location = (300, -200)
    multiply_freq.operation = "MULTIPLY"
    multiply_freq.inputs[1].default_value = frequency

    # Wave axis selection
    wave_axis_map = {"X": 0, "Y": 1, "Z": 2}
    links.new(separate.outputs[wave_axis_map.get(wave_axis, 0)], multiply_freq.inputs[0])

    # Add phase
    add_phase = nodes.new("ShaderNodeMath")
    add_phase.location = (450, -200)
    add_phase.operation = "ADD"
    add_phase.inputs[1].default_value = phase
    links.new(multiply_freq.outputs["Value"], add_phase.inputs[0])

    # Sine wave
    sine = nodes.new("ShaderNodeMath")
    sine.location = (600, -200)
    sine.operation = "SINE"
    links.new(add_phase.outputs["Value"], sine.inputs[0])

    # Multiply by amplitude
    multiply_amp = nodes.new("ShaderNodeMath")
    multiply_amp.location = (750, -200)
    multiply_amp.operation = "MULTIPLY"
    multiply_amp.inputs[1].default_value = amplitude
    links.new(sine.outputs["Value"], multiply_amp.inputs[0])

    # Create offset vector
    combine = nodes.new("ShaderNodeCombineXYZ")
    combine.location = (900, -200)
    axis_map = {"X": 0, "Y": 1, "Z": 2}
    # Connect to the appropriate axis
    links.new(multiply_amp.outputs["Value"], combine.inputs[axis_map.get(axis, 2)])

    # Set position
    set_position = nodes.new("GeometryNodeSetPosition")
    set_position.location = (600, 0)

    # Connect nodes
    links.new(input_node.outputs[0], subdivide.inputs["Mesh"])
    links.new(subdivide.outputs["Mesh"], set_position.inputs["Geometry"])
    links.new(combine.outputs["Vector"], set_position.inputs["Offset"])
    links.new(set_position.outputs["Geometry"], output_node.inputs[0])


def create_twist_setup(nodes, links, input_node, output_node, parameters):
    """Create twist deformation node setup."""

    angle = parameters.get("angle", pi)  # Radians per unit of length along the axis
    axis = parameters.get("axis", "Z")  # Twist axis

    # Subdivide for smoother deformation
    subdivide = nodes.new("GeometryNodeSubdivideMesh")
    subdivide.location = (0, 0)
    subdivide.inputs["Level"].default_value = parameters.get("subdivisions", 3)

    # Position node
    position = nodes.new("GeometryNodeInputPosition")
    position.location = (0, -200)

    # Separate XYZ
    separate = nodes.new("ShaderNodeSeparateXYZ")
    separate.location = (150, -200)
    links.new(position.outputs["Position"], separate.inputs["Vector"])

    # Calculate twist amount based on Z position
    axis_map = {"X": 0, "Y": 1, "Z": 2}
    multiply = nodes.new("ShaderNodeMath")
    multiply.location = (300, -200)
    multiply.operation = "MULTIPLY"
    multiply.inputs[1].default_value = angle
    links.new(separate.outputs[axis_map.get(axis, 2)], multiply.inputs[0])

    # Create rotation axis vector
    combine_axis = nodes.new("ShaderNodeCombineXYZ")
    combine_axis.location = (300, -350)
    combine_axis.inputs[axis_map.get(axis, 2)].default_value = 1.0

    # Rotate around axis
    # Vector Rotate (not the rotation-socket based Rotate Vector) supports axis/angle.
    rotate = nodes.new("ShaderNodeVectorRotate")
    rotate.location = (450, -200)
    rotate.rotation_type = "AXIS_ANGLE"
    links.new(position.outputs["Position"], rotate.inputs["Vector"])
    links.new(combine_axis.outputs["Vector"], rotate.inputs["Axis"])
    links.new(multiply.outputs["Value"], rotate.inputs["Angle"])

    # Calculate offset (new position - old position)
    vector_sub = nodes.new("ShaderNodeVectorMath")
    vector_sub.location = (600, -200)
    vector_sub.operation = "SUBTRACT"
    links.new(rotate.outputs["Vector"], vector_sub.inputs[0])
    links.new(position.outputs["Position"], vector_sub.inputs[1])

    # Set position
    set_position = nodes.new("GeometryNodeSetPosition")
    set_position.location = (450, 0)

    # Connect nodes
    links.new(input_node.outputs[0], subdivide.inputs["Mesh"])
    links.new(subdivide.outputs["Mesh"], set_position.inputs["Geometry"])
    links.new(vector_sub.outputs["Vector"], set_position.inputs["Offset"])
    links.new(set_position.outputs["Geometry"], output_node.inputs[0])


def create_noise_displace_setup(nodes, links, input_node, output_node, parameters):
    """Create noise-based displacement node setup."""

    strength = parameters.get("strength", 0.5)
    scale = parameters.get("scale", 5.0)
    detail = parameters.get("detail", 2.0)
    roughness = parameters.get("roughness", 0.5)
    use_normals = parameters.get("use_normals", True)

    # Subdivide for smoother displacement
    subdivide = nodes.new("GeometryNodeSubdivideMesh")
    subdivide.location = (0, 0)
    subdivide.inputs["Level"].default_value = parameters.get("subdivisions", 3)

    # Position node for noise input
    position = nodes.new("GeometryNodeInputPosition")
    position.location = (0, -200)

    # Noise texture
    noise = nodes.new("ShaderNodeTexNoise")
    noise.location = (150, -200)
    noise.inputs["Scale"].default_value = scale
    noise.inputs["Detail"].default_value = detail
    noise.inputs["Roughness"].default_value = roughness
    links.new(position.outputs["Position"], noise.inputs["Vector"])

    # Multiply noise by strength
    multiply = nodes.new("ShaderNodeMath")
    multiply.location = (300, -200)
    multiply.operation = "MULTIPLY"
    multiply.inputs[1].default_value = strength
    links.new(noise.outputs["Fac"], multiply.inputs[0])

    # Set position
    set_position = nodes.new("GeometryNodeSetPosition")
    set_position.location = (450, 0)

    if use_normals:
        # Normal node
        normal = nodes.new("GeometryNodeInputNormal")
        normal.location = (150, -350)

        # Multiply normal by displacement amount
        vector_multiply = nodes.new("ShaderNodeVectorMath")
        vector_multiply.location = (450, -200)
        vector_multiply.operation = "SCALE"
        links.new(normal.outputs["Normal"], vector_multiply.inputs[0])
        links.new(multiply.outputs["Value"], vector_multiply.inputs["Scale"])
        links.new(vector_multiply.outputs["Vector"], set_position.inputs["Offset"])
    else:
        # Create offset vector (just Z displacement)
        combine = nodes.new("ShaderNodeCombineXYZ")
        combine.location = (450, -200)
        links.new(multiply.outputs["Value"], combine.inputs["Z"])
        links.new(combine.outputs["Vector"], set_position.inputs["Offset"])

    # Connect nodes
    links.new(input_node.outputs[0], subdivide.inputs["Mesh"])
    links.new(subdivide.outputs["Mesh"], set_position.inputs["Geometry"])
    links.new(set_position.outputs["Geometry"], output_node.inputs[0])


def create_extrude_setup(nodes, links, input_node, output_node, parameters):
    """Create extrusion node setup."""

    offset = parameters.get("offset", 1.0)
    # Blender's own default; matters for connected faces that are not coplanar.
    individual = parameters.get("individual", True)

    # Extrude mesh
    extrude = nodes.new("GeometryNodeExtrudeMesh")
    extrude.location = (200, 0)
    extrude.mode = "FACES"
    extrude.inputs["Individual"].default_value = bool(individual)
    extrude.inputs["Offset Scale"].default_value = offset

    # Optionally scale the top
    top_scale = parameters.get("top_scale", 1.0)
    if top_scale != 1.0:
        scale_elements = nodes.new("GeometryNodeScaleElements")
        scale_elements.location = (400, 0)
        scale_elements.inputs["Scale"].default_value = top_scale
        links.new(input_node.outputs[0], extrude.inputs["Mesh"])
        links.new(extrude.outputs["Mesh"], scale_elements.inputs["Geometry"])
        links.new(extrude.outputs["Top"], scale_elements.inputs["Selection"])
        links.new(scale_elements.outputs["Geometry"], output_node.inputs[0])
    else:
        links.new(input_node.outputs[0], extrude.inputs["Mesh"])
        links.new(extrude.outputs["Mesh"], output_node.inputs[0])


def create_volume_setup(nodes, links, _input_node, output_node, parameters):
    """Create volume/voxel-based setup."""

    density = parameters.get("density", 1.0)
    size_x = parameters.get("size_x", 5.0)
    size_y = parameters.get("size_y", 5.0)
    size_z = parameters.get("size_z", 5.0)
    threshold = parameters.get("threshold", 0.1)

    # Volume cube
    volume_cube = nodes.new("GeometryNodeVolumeCube")
    volume_cube.location = (0, 0)
    volume_cube.inputs["Density"].default_value = density
    # Blender 4.x exposes the bounds as Min/Max corners.
    volume_cube.inputs["Min"].default_value = (-size_x / 2, -size_y / 2, -size_z / 2)
    volume_cube.inputs["Max"].default_value = (size_x / 2, size_y / 2, size_z / 2)

    # Volume to mesh
    volume_to_mesh = nodes.new("GeometryNodeVolumeToMesh")
    volume_to_mesh.location = (200, 0)
    volume_to_mesh.inputs["Threshold"].default_value = threshold

    # Smooth
    set_smooth = nodes.new("GeometryNodeSetShadeSmooth")
    set_smooth.location = (400, 0)

    # Connect nodes
    links.new(volume_cube.outputs["Volume"], volume_to_mesh.inputs["Volume"])
    links.new(volume_to_mesh.outputs["Mesh"], set_smooth.inputs["Geometry"])
    links.new(set_smooth.outputs["Geometry"], output_node.inputs[0])


def create_voronoi_scatter_setup(nodes, links, input_node, output_node, parameters):
    """Create Voronoi-based point scattering."""

    scale = parameters.get("scale", 5.0)
    randomness = parameters.get("randomness", 1.0)
    instance_scale = parameters.get("instance_scale", 0.1)

    # Position for voronoi input
    position = nodes.new("GeometryNodeInputPosition")
    position.location = (-200, -200)

    # Voronoi texture for cell centers
    voronoi = nodes.new("ShaderNodeTexVoronoi")
    voronoi.location = (0, -200)
    voronoi.feature = "SMOOTH_F1"
    voronoi.inputs["Scale"].default_value = scale
    voronoi.inputs["Randomness"].default_value = randomness
    links.new(position.outputs["Position"], voronoi.inputs["Vector"])

    # Distribute points
    distribute = nodes.new("GeometryNodeDistributePointsOnFaces")
    distribute.location = (200, 0)
    distribute.distribute_method = "POISSON"
    distribute.inputs["Distance Min"].default_value = 1.0 / scale

    # Instance cube
    cube = nodes.new("GeometryNodeMeshCube")
    cube.location = (200, 200)
    cube.inputs["Size"].default_value = (instance_scale, instance_scale, instance_scale)

    # Instance on points
    instance = nodes.new("GeometryNodeInstanceOnPoints")
    instance.location = (400, 0)

    # Use the voronoi cell distance for instance scale variation

    # Map range for scale
    map_range = nodes.new("ShaderNodeMapRange")
    map_range.location = (350, -200)
    map_range.inputs["From Min"].default_value = 0.0
    map_range.inputs["From Max"].default_value = 1.0
    map_range.inputs["To Min"].default_value = 0.5
    map_range.inputs["To Max"].default_value = 1.5
    links.new(voronoi.outputs["Distance"], map_range.inputs["Value"])
    links.new(map_range.outputs["Result"], instance.inputs["Scale"])

    # Realize instances
    realize = nodes.new("GeometryNodeRealizeInstances")
    realize.location = (600, 0)

    # Connect nodes
    links.new(input_node.outputs[0], distribute.inputs["Mesh"])
    links.new(distribute.outputs["Points"], instance.inputs["Points"])
    links.new(cube.outputs["Mesh"], instance.inputs["Instance"])
    links.new(instance.outputs["Instances"], realize.inputs["Geometry"])
    links.new(realize.outputs["Geometry"], output_node.inputs[0])


def create_mesh_to_points_setup(nodes, links, input_node, output_node, parameters):
    """Convert mesh vertices to point cloud with instances."""

    point_radius = parameters.get("point_radius", 0.05)
    use_spheres = parameters.get("use_spheres", True)

    # Mesh to points
    mesh_to_points = nodes.new("GeometryNodeMeshToPoints")
    mesh_to_points.location = (200, 0)
    mesh_to_points.mode = "VERTICES"

    if use_spheres:
        # Create sphere instances
        sphere = nodes.new("GeometryNodeMeshIcoSphere")
        sphere.location = (200, 200)
        sphere.inputs["Radius"].default_value = point_radius
        sphere.inputs["Subdivisions"].default_value = 2

        # Instance on points
        instance = nodes.new("GeometryNodeInstanceOnPoints")
        instance.location = (400, 0)

        # Realize instances
        realize = nodes.new("GeometryNodeRealizeInstances")
        realize.location = (600, 0)

        links.new(input_node.outputs[0], mesh_to_points.inputs["Mesh"])
        links.new(mesh_to_points.outputs["Points"], instance.inputs["Points"])
        links.new(sphere.outputs["Mesh"], instance.inputs["Instance"])
        links.new(instance.outputs["Instances"], realize.inputs["Geometry"])
        links.new(realize.outputs["Geometry"], output_node.inputs[0])
    else:
        # Just output points with radius
        set_radius = nodes.new("GeometryNodeSetPointRadius")
        set_radius.location = (400, 0)
        set_radius.inputs["Radius"].default_value = point_radius

        links.new(input_node.outputs[0], mesh_to_points.inputs["Mesh"])
        links.new(mesh_to_points.outputs["Points"], set_radius.inputs["Points"])
        links.new(set_radius.outputs["Points"], output_node.inputs[0])


def create_crystal_material(obj, parameters):
    """Create a glass/translucent crystal material (assigned by a Set Material node).

    Parameters:
        obj: The object the crystals belong to (names the material)
        parameters: Dict with optional color settings
            - crystal_color: RGB(A), default (0.8, 0.85, 1.0, 1.0)
            - crystal_transmission: float, default 0.9
            - crystal_roughness: float, default 0.1
            - crystal_ior: float, default 1.45
    """
    # Get color parameters
    base_color = rgba(parameters.get("crystal_color"), (0.8, 0.85, 1.0))
    transmission = parameters.get("crystal_transmission", 0.9)
    roughness = parameters.get("crystal_roughness", 0.1)
    ior = parameters.get("crystal_ior", 1.45)

    # Create material
    mat_name = f"{obj.name}_CrystalMaterial"
    mat = bpy.data.materials.new(name=mat_name)
    mat.use_nodes = True

    nodes = mat.node_tree.nodes
    links = mat.node_tree.links

    # Clear default nodes
    nodes.clear()

    # Create Principled BSDF
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (0, 0)
    bsdf.inputs["Base Color"].default_value = base_color
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["IOR"].default_value = ior

    # Set transmission (glass-like)
    # Blender 4.0+ uses "Transmission Weight", older uses "Transmission"
    try:
        bsdf.inputs["Transmission Weight"].default_value = transmission
    except KeyError:
        bsdf.inputs["Transmission"].default_value = transmission

    # Set subsurface for inner glow effect
    try:
        bsdf.inputs["Subsurface Weight"].default_value = 0.1
        bsdf.inputs["Subsurface Radius"].default_value = (0.1, 0.1, 0.1)
    except KeyError:
        # Older Blender versions
        pass

    # Create output node
    output = nodes.new("ShaderNodeOutputMaterial")
    output.location = (300, 0)

    # Connect BSDF to output
    links.new(bsdf.outputs["BSDF"], output.inputs["Surface"])

    return mat


def create_crystal_scatter_setup(nodes, links, input_node, output_node, parameters):
    """Create crystal scatter node setup with procedural crystal generation.

    Distributes faceted crystal shapes across a mesh surface with normal alignment,
    random height/scale variation, and optional glass material.

    Parameters:
        density (float): Crystal distribution density (default: 10.0)
        seed (int): Random seed for variation (default: 0)
        crystal_scale (float): Global scale multiplier (default: 1.0)
        crystal_height_min (float): Minimum crystal height (default: 0.1)
        crystal_height_max (float): Maximum crystal height (default: 0.5)
        crystal_radius (float): Crystal base radius (default: 0.05)
        facets (int): Number of facets, 6=hexagonal, 8=octagonal (default: 6)
        tilt_variance (float): Max tilt from normal in radians (default: 0.3)
        scale_variance (float): Scale randomization amount (default: 0.2)
        use_poisson (bool): Use Poisson disk for even spacing (default: True)
        apply_crystal_material (bool): Apply glass material (default: False)
    """
    # Extract parameters with defaults
    density = parameters.get("density", 10.0)
    seed = parameters.get("seed", 0)
    crystal_scale = parameters.get("crystal_scale", 1.0)
    height_min = parameters.get("crystal_height_min", 0.1)
    height_max = parameters.get("crystal_height_max", 0.5)
    crystal_radius = parameters.get("crystal_radius", 0.05)
    facets = parameters.get("facets", 6)
    tilt_variance = parameters.get("tilt_variance", 0.3)
    scale_variance = parameters.get("scale_variance", 0.2)
    use_poisson = parameters.get("use_poisson", True)

    # ----- Create Crystal Mesh (Cone with pointed tip) -----
    crystal_cone = nodes.new("GeometryNodeMeshCone")
    crystal_cone.location = (0, 300)
    crystal_cone.inputs["Vertices"].default_value = facets
    crystal_cone.inputs["Radius Top"].default_value = 0.0  # Pointed tip
    crystal_cone.inputs["Radius Bottom"].default_value = crystal_radius
    crystal_cone.inputs["Depth"].default_value = 1.0  # scaled to the requested height per instance

    # Set shade smooth for crystal surfaces
    set_smooth = nodes.new("GeometryNodeSetShadeSmooth")
    set_smooth.location = (200, 300)
    links.new(crystal_cone.outputs["Mesh"], set_smooth.inputs["Geometry"])

    # ----- Distribute Points on Surface -----
    distribute = nodes.new("GeometryNodeDistributePointsOnFaces")
    distribute.location = (0, 0)
    distribute.distribute_method = "POISSON" if use_poisson else "RANDOM"

    # Set density based on distribution method (Blender 4.0+ API)
    if use_poisson:
        # POISSON mode uses "Distance Min", "Density Max", and "Density Factor"
        # Convert density to minimum distance (inverse relationship)
        # Higher density = smaller distance between points
        distance_min = 1.0 / max(density, 0.1) * 0.5  # Scale factor for reasonable distances
        distribute.inputs["Distance Min"].default_value = max(0.01, distance_min)
        # Density Max controls maximum points per area - must be set for POISSON to work
        distribute.inputs["Density Max"].default_value = density * 10.0
        distribute.inputs["Density Factor"].default_value = 1.0
    else:
        # RANDOM mode uses "Density"
        distribute.inputs["Density"].default_value = density

    distribute.inputs["Seed"].default_value = seed

    # Connect input geometry
    links.new(input_node.outputs[0], distribute.inputs["Mesh"])

    # ----- Random Height Variation -----
    random_height = nodes.new("FunctionNodeRandomValue")
    random_height.location = (200, -100)
    random_height.data_type = "FLOAT"
    random_height.inputs["Min"].default_value = height_min * crystal_scale
    random_height.inputs["Max"].default_value = height_max * crystal_scale
    random_height.inputs["Seed"].default_value = seed + 1

    # ----- Create Scale Vector -----
    # Scale X/Y proportionally, Z is the height
    combine_scale = nodes.new("ShaderNodeCombineXYZ")
    combine_scale.location = (400, -100)

    # Base scale with variance for X and Y
    random_xy_scale = nodes.new("FunctionNodeRandomValue")
    random_xy_scale.location = (200, -250)
    random_xy_scale.data_type = "FLOAT"
    min_xy = crystal_scale * (1 - scale_variance)
    max_xy = crystal_scale * (1 + scale_variance)
    random_xy_scale.inputs["Min"].default_value = min_xy
    random_xy_scale.inputs["Max"].default_value = max_xy
    random_xy_scale.inputs["Seed"].default_value = seed + 3

    links.new(random_xy_scale.outputs["Value"], combine_scale.inputs["X"])
    links.new(random_xy_scale.outputs["Value"], combine_scale.inputs["Y"])
    links.new(random_height.outputs["Value"], combine_scale.inputs["Z"])

    # ----- Random Tilt Variation -----
    random_tilt = nodes.new("FunctionNodeRandomValue")
    random_tilt.location = (200, -550)
    random_tilt.data_type = "FLOAT_VECTOR"
    random_tilt.inputs["Min"].default_value = (-tilt_variance, -tilt_variance, 0)
    random_tilt.inputs["Max"].default_value = (tilt_variance, tilt_variance, 2 * pi)
    random_tilt.inputs["Seed"].default_value = seed + 2

    rotation = _rotate_local(nodes, links, distribute.outputs["Rotation"], random_tilt.outputs["Value"], (400, -450))

    # ----- Instance Crystals on Points -----
    instance = nodes.new("GeometryNodeInstanceOnPoints")
    instance.location = (600, 0)
    links.new(distribute.outputs["Points"], instance.inputs["Points"])
    links.new(set_smooth.outputs["Geometry"], instance.inputs["Instance"])
    links.new(combine_scale.outputs["Vector"], instance.inputs["Scale"])
    links.new(rotation, instance.inputs["Rotation"])

    # ----- Realize Instances -----
    realize = nodes.new("GeometryNodeRealizeInstances")
    realize.location = (800, 0)
    links.new(instance.outputs["Instances"], realize.inputs["Geometry"])

    # Connect to output
    links.new(realize.outputs["Geometry"], output_node.inputs[0])


def create_crystal_cluster_setup(nodes, links, input_node, output_node, parameters):
    """Create clustered crystal formation using Voronoi-based distribution.

    Creates groups of crystals at cluster centers, simulating natural crystal
    formations like geodes or mineral deposits.

    Parameters:
        cluster_scale (float): Voronoi cell size, larger = fewer clusters (default: 5.0)
        cluster_density (float): Density of cluster centers (default: 5.0)
        crystals_per_cluster_min (int): Min crystals per cluster (default: 2)
        crystals_per_cluster_max (int): Max crystals per cluster (default: 5)
        cluster_radius (float): Spread of crystals within cluster (default: 0.3)
        crystal_height_min (float): Minimum crystal height (default: 0.1)
        crystal_height_max (float): Maximum crystal height (default: 0.4)
        crystal_radius (float): Crystal base radius (default: 0.04)
        facets (int): Number of facets (default: 6)
        seed (int): Random seed (default: 0)
        tilt_variance (float): Max tilt from normal (default: 0.4)
    """
    # Extract parameters
    cluster_scale = parameters.get("cluster_scale", 5.0)
    cluster_density = parameters.get("cluster_density", 5.0)
    crystals_min = parameters.get("crystals_per_cluster_min", 2)
    crystals_max = parameters.get("crystals_per_cluster_max", 5)
    cluster_radius = parameters.get("cluster_radius", 0.3)
    height_min = parameters.get("crystal_height_min", 0.1)
    height_max = parameters.get("crystal_height_max", 0.4)
    crystal_rad = parameters.get("crystal_radius", 0.04)
    facets = parameters.get("facets", 6)
    seed = parameters.get("seed", 0)
    tilt_variance = parameters.get("tilt_variance", 0.4)

    # ----- Create Crystal Mesh -----
    crystal_cone = nodes.new("GeometryNodeMeshCone")
    crystal_cone.location = (0, 400)
    crystal_cone.inputs["Vertices"].default_value = facets
    crystal_cone.inputs["Radius Top"].default_value = 0.0
    crystal_cone.inputs["Radius Bottom"].default_value = crystal_rad
    crystal_cone.inputs["Depth"].default_value = 1.0  # scaled to the requested height per instance

    set_smooth = nodes.new("GeometryNodeSetShadeSmooth")
    set_smooth.location = (200, 400)
    links.new(crystal_cone.outputs["Mesh"], set_smooth.inputs["Geometry"])

    # ----- Voronoi Texture for Cluster Detection -----
    position = nodes.new("GeometryNodeInputPosition")
    position.location = (-200, -200)

    voronoi = nodes.new("ShaderNodeTexVoronoi")
    voronoi.location = (0, -200)
    voronoi.feature = "F1"
    voronoi.inputs["Scale"].default_value = cluster_scale
    voronoi.inputs["Randomness"].default_value = 1.0
    links.new(position.outputs["Position"], voronoi.inputs["Vector"])

    # ----- Map Voronoi Distance to Density Mask -----
    # Crystals grow more densely near Voronoi cell centers
    map_range = nodes.new("ShaderNodeMapRange")
    map_range.location = (200, -200)
    map_range.inputs["From Min"].default_value = 0.0
    map_range.inputs["From Max"].default_value = 0.5
    map_range.inputs["To Min"].default_value = cluster_density * 2
    map_range.inputs["To Max"].default_value = cluster_density * 0.1
    map_range.clamp = True
    links.new(voronoi.outputs["Distance"], map_range.inputs["Value"])

    # ----- Distribute Cluster Center Points -----
    distribute = nodes.new("GeometryNodeDistributePointsOnFaces")
    distribute.location = (400, 0)
    distribute.distribute_method = "POISSON"
    distribute.inputs["Seed"].default_value = seed
    # For POISSON mode: set minimum distance, density max, and connect density factor
    # Lower distance = more points
    distribute.inputs["Distance Min"].default_value = 0.1 / max(cluster_density, 0.1)
    # Density Max must be set for POISSON to generate points
    distribute.inputs["Density Max"].default_value = cluster_density * 10.0

    links.new(input_node.outputs[0], distribute.inputs["Mesh"])
    links.new(map_range.outputs["Result"], distribute.inputs["Density Factor"])

    # ----- Random Number of Crystals per Cluster -----
    random_count = nodes.new("FunctionNodeRandomValue")
    random_count.location = (400, -150)
    random_count.data_type = "INT"
    random_count.inputs["Min"].default_value = min(crystals_min, crystals_max)
    random_count.inputs["Max"].default_value = crystals_max
    random_count.inputs["Seed"].default_value = seed + 10
    capture_count = nodes.new("GeometryNodeCaptureAttribute")
    capture_count.location = (550, 0)
    capture_count.capture_items.new("INT", "Count")
    links.new(distribute.outputs["Points"], capture_count.inputs["Geometry"])
    links.new(random_count.outputs["Value"], capture_count.inputs["Count"])

    # ----- Ring of Points Around Each Cluster Center -----
    circle = nodes.new("GeometryNodeCurvePrimitiveCircle")
    circle.location = (400, 200)
    circle.mode = "RADIUS"
    circle.inputs["Radius"].default_value = cluster_radius
    curve_to_points = nodes.new("GeometryNodeCurveToPoints")
    curve_to_points.location = (600, 200)
    curve_to_points.mode = "COUNT"
    curve_to_points.inputs["Count"].default_value = crystals_max
    links.new(circle.outputs["Curve"], curve_to_points.inputs["Curve"])
    index = nodes.new("GeometryNodeInputIndex")
    index.location = (600, 350)
    capture_index = nodes.new("GeometryNodeCaptureAttribute")
    capture_index.location = (750, 200)
    capture_index.capture_items.new("INT", "Index")
    links.new(curve_to_points.outputs["Points"], capture_index.inputs["Geometry"])
    links.new(index.outputs["Index"], capture_index.inputs["Index"])

    # ----- Lay the Rings on the Surface, Randomly Spun -----
    instance_clusters = nodes.new("GeometryNodeInstanceOnPoints")
    instance_clusters.location = (700, 0)
    links.new(capture_count.outputs["Geometry"], instance_clusters.inputs["Points"])
    links.new(capture_index.outputs["Geometry"], instance_clusters.inputs["Instance"])
    random_spin = nodes.new("FunctionNodeRandomValue")
    random_spin.location = (400, -300)
    random_spin.data_type = "FLOAT_VECTOR"
    random_spin.inputs["Min"].default_value = (0, 0, 0)
    random_spin.inputs["Max"].default_value = (0, 0, 2 * pi)
    random_spin.inputs["Seed"].default_value = seed + 5
    cluster_rotation = _rotate_local(nodes, links, distribute.outputs["Rotation"], random_spin.outputs["Value"], (500, -300))
    links.new(cluster_rotation, instance_clusters.inputs["Rotation"])

    realize_clusters = nodes.new("GeometryNodeRealizeInstances")
    realize_clusters.location = (800, 0)
    links.new(instance_clusters.outputs["Instances"], realize_clusters.inputs["Geometry"])

    # Keep only the first "Count" ring points of every cluster.
    surplus = nodes.new("FunctionNodeCompare")
    surplus.location = (800, 150)
    surplus.data_type = "INT"
    surplus.operation = "GREATER_EQUAL"
    links.new(capture_index.outputs["Index"], surplus.inputs["A"])
    links.new(capture_count.outputs["Count"], surplus.inputs["B"])
    trim = nodes.new("GeometryNodeDeleteGeometry")
    trim.location = (900, 0)
    trim.domain = "POINT"
    links.new(realize_clusters.outputs["Geometry"], trim.inputs["Geometry"])
    links.new(surplus.outputs["Result"], trim.inputs["Selection"])

    # ----- Random Height for Each Crystal -----
    random_height = nodes.new("FunctionNodeRandomValue")
    random_height.location = (800, -150)
    random_height.data_type = "FLOAT"
    random_height.inputs["Min"].default_value = height_min
    random_height.inputs["Max"].default_value = height_max
    random_height.inputs["Seed"].default_value = seed + 1

    # Scale vector
    combine_scale = nodes.new("ShaderNodeCombineXYZ")
    combine_scale.location = (950, -150)
    combine_scale.inputs["X"].default_value = 1.0
    combine_scale.inputs["Y"].default_value = 1.0
    links.new(random_height.outputs["Value"], combine_scale.inputs["Z"])

    # Random tilt
    random_tilt = nodes.new("FunctionNodeRandomValue")
    random_tilt.location = (800, -600)
    random_tilt.data_type = "FLOAT_VECTOR"
    random_tilt.inputs["Min"].default_value = (-tilt_variance, -tilt_variance, 0)
    random_tilt.inputs["Max"].default_value = (tilt_variance, tilt_variance, 2 * pi)
    random_tilt.inputs["Seed"].default_value = seed + 2

    # The surface rotation was captured with the cluster points and survives Realize.
    rotation = _rotate_local(nodes, links, distribute.outputs["Rotation"], random_tilt.outputs["Value"], (950, -400))

    # ----- Instance Crystals on Cluster Points -----
    instance_crystals = nodes.new("GeometryNodeInstanceOnPoints")
    instance_crystals.location = (1000, 0)
    links.new(trim.outputs["Geometry"], instance_crystals.inputs["Points"])
    links.new(set_smooth.outputs["Geometry"], instance_crystals.inputs["Instance"])
    links.new(combine_scale.outputs["Vector"], instance_crystals.inputs["Scale"])
    links.new(rotation, instance_crystals.inputs["Rotation"])

    # ----- Final Realize -----
    realize_final = nodes.new("GeometryNodeRealizeInstances")
    realize_final.location = (1200, 0)
    links.new(instance_crystals.outputs["Instances"], realize_final.inputs["Geometry"])

    # Connect to output
    links.new(realize_final.outputs["Geometry"], output_node.inputs[0])


# =============================================================================
# DATA-DRIVEN MUTATION/GROWTH WORKFLOW NODES
# =============================================================================


def create_proximity_mask_setup(nodes, links, input_node, output_node, parameters):
    """Create proximity-based mask for spatial awareness.

    Uses Geometry Proximity to measure distance from vertices to a target,
    creating a mask for localized effects like growth or mutation. The mask is
    0 at the target and 1 from max_distance outward; invert swaps the two.

    Parameters:
        target_object: Name of object to measure distance to (required)
        max_distance: Maximum distance for influence (default: 2.0)
        falloff: Falloff curve type - LINEAR, SMOOTH, SHARP (default: SMOOTH)
        invert: Invert the mask (default: False)
        store_attribute: Name to store result as (default: "proximity_mask")
    """
    target_object = parameters.get("target_object")
    max_distance = parameters.get("max_distance", 2.0)
    falloff = parameters.get("falloff", "SMOOTH")
    invert = parameters.get("invert", False)
    attribute_name = parameters.get("store_attribute", "proximity_mask")

    if not target_object:
        raise ScriptError("proximity_mask needs parameters.target_object")
    proximity = _target_proximity(nodes, links, target_object, 0)

    # Map Range to convert distance to 0-1 mask
    map_range = nodes.new("ShaderNodeMapRange")
    map_range.location = (200, -100)
    map_range.inputs["From Min"].default_value = 0.0
    map_range.inputs["From Max"].default_value = max_distance
    map_range.inputs["To Min"].default_value = 1.0 if invert else 0.0
    map_range.inputs["To Max"].default_value = 0.0 if invert else 1.0
    map_range.clamp = True

    links.new(proximity.outputs["Distance"], map_range.inputs["Value"])

    # Apply falloff curve
    if falloff == "SMOOTH":
        # Smooth falloff using power curve
        power = nodes.new("ShaderNodeMath")
        power.location = (400, -100)
        power.operation = "POWER"
        power.inputs[1].default_value = 2.0  # Quadratic falloff
        links.new(map_range.outputs["Result"], power.inputs[0])
        mask_output = power.outputs["Value"]
    elif falloff == "SHARP":
        # Sharp falloff using greater power
        power = nodes.new("ShaderNodeMath")
        power.location = (400, -100)
        power.operation = "POWER"
        power.inputs[1].default_value = 4.0
        links.new(map_range.outputs["Result"], power.inputs[0])
        mask_output = power.outputs["Value"]
    else:
        # Linear falloff - direct from map range
        mask_output = map_range.outputs["Result"]

    # Store as named attribute for shader access
    store_attr = nodes.new("GeometryNodeStoreNamedAttribute")
    store_attr.location = (600, 0)
    store_attr.data_type = "FLOAT"
    store_attr.domain = "POINT"
    store_attr.inputs["Name"].default_value = attribute_name

    links.new(input_node.outputs[0], store_attr.inputs["Geometry"])
    links.new(mask_output, store_attr.inputs["Value"])

    # Connect to output
    links.new(store_attr.outputs["Geometry"], output_node.inputs[0])


def create_blur_attribute_setup(nodes, links, input_node, output_node, parameters):
    """Create attribute blur for smoothing data across mesh surface.

    Blurs a named attribute to create smooth transitions, useful for
    organic growth effects and preventing harsh boundaries.

    Parameters:
        attribute_name: Name of attribute to blur (default: "proximity_mask")
        iterations: Number of blur passes (default: 5)
        output_attribute: Name for blurred result (default: "blurred_mask")
    """
    attribute_name = parameters.get("attribute_name", "proximity_mask")
    iterations = parameters.get("iterations", 5)
    output_name = parameters.get("output_attribute", "blurred_mask")

    # Input named attribute
    input_attr = nodes.new("GeometryNodeInputNamedAttribute")
    input_attr.location = (-200, -100)
    input_attr.data_type = "FLOAT"
    input_attr.inputs["Name"].default_value = attribute_name

    # Blur the attribute
    blur = nodes.new("GeometryNodeBlurAttribute")
    blur.location = (0, -100)
    blur.data_type = "FLOAT"
    blur.inputs["Iterations"].default_value = iterations

    links.new(input_attr.outputs["Attribute"], blur.inputs["Value"])

    # Store blurred result
    store_attr = nodes.new("GeometryNodeStoreNamedAttribute")
    store_attr.location = (200, 0)
    store_attr.data_type = "FLOAT"
    store_attr.domain = "POINT"
    store_attr.inputs["Name"].default_value = output_name

    links.new(input_node.outputs[0], store_attr.inputs["Geometry"])
    links.new(blur.outputs["Value"], store_attr.inputs["Value"])

    # Connect to output
    links.new(store_attr.outputs["Geometry"], output_node.inputs[0])


def create_map_range_displacement_setup(nodes, links, input_node, output_node, parameters):
    """Create map range controlled displacement.

    Reads a named attribute and uses Map Range to control displacement
    intensity along vertex normals.

    Parameters:
        attribute_name: Source attribute name (default: "blurred_mask")
        displacement_min: Minimum displacement (default: 0.0)
        displacement_max: Maximum displacement (default: 0.5)
        use_voronoi: Add Voronoi texture variation (default: True)
        voronoi_scale: Scale of Voronoi pattern (default: 5.0)
        store_attribute: Store final displacement value (default: "displacement_amount")
    """
    attribute_name = parameters.get("attribute_name", "blurred_mask")
    disp_min = parameters.get("displacement_min", 0.0)
    disp_max = parameters.get("displacement_max", 0.5)
    use_voronoi = parameters.get("use_voronoi", True)
    voronoi_scale = parameters.get("voronoi_scale", 5.0)
    output_attr = parameters.get("store_attribute", "displacement_amount")

    # Read mask attribute
    input_attr = nodes.new("GeometryNodeInputNamedAttribute")
    input_attr.location = (-200, -100)
    input_attr.data_type = "FLOAT"
    input_attr.inputs["Name"].default_value = attribute_name

    # Position for textures
    position = nodes.new("GeometryNodeInputPosition")
    position.location = (-200, -300)

    # Normal for displacement direction
    normal = nodes.new("GeometryNodeInputNormal")
    normal.location = (-200, -400)

    if use_voronoi:
        # Voronoi texture for organic bumps
        voronoi = nodes.new("ShaderNodeTexVoronoi")
        voronoi.location = (0, -300)
        voronoi.feature = "F1"
        voronoi.inputs["Scale"].default_value = voronoi_scale
        links.new(position.outputs["Position"], voronoi.inputs["Vector"])

        # Multiply mask by Voronoi
        multiply = nodes.new("ShaderNodeMath")
        multiply.location = (200, -200)
        multiply.operation = "MULTIPLY"
        links.new(input_attr.outputs["Attribute"], multiply.inputs[0])
        links.new(voronoi.outputs["Distance"], multiply.inputs[1])
        mask_value = multiply.outputs["Value"]
    else:
        mask_value = input_attr.outputs["Attribute"]

    # Map range for displacement intensity
    map_range = nodes.new("ShaderNodeMapRange")
    map_range.location = (400, -200)
    map_range.inputs["From Min"].default_value = 0.0
    map_range.inputs["From Max"].default_value = 1.0
    map_range.inputs["To Min"].default_value = disp_min
    map_range.inputs["To Max"].default_value = disp_max
    links.new(mask_value, map_range.inputs["Value"])

    # Scale normal by displacement amount
    vector_scale = nodes.new("ShaderNodeVectorMath")
    vector_scale.location = (600, -300)
    vector_scale.operation = "SCALE"
    links.new(normal.outputs["Normal"], vector_scale.inputs[0])
    links.new(map_range.outputs["Result"], vector_scale.inputs["Scale"])

    # Set position with displacement
    set_position = nodes.new("GeometryNodeSetPosition")
    set_position.location = (800, 0)
    links.new(input_node.outputs[0], set_position.inputs["Geometry"])
    links.new(vector_scale.outputs["Vector"], set_position.inputs["Offset"])

    # Store displacement amount as attribute for shader
    store_attr = nodes.new("GeometryNodeStoreNamedAttribute")
    store_attr.location = (1000, 0)
    store_attr.data_type = "FLOAT"
    store_attr.domain = "POINT"
    store_attr.inputs["Name"].default_value = output_attr
    links.new(set_position.outputs["Geometry"], store_attr.inputs["Geometry"])
    links.new(map_range.outputs["Result"], store_attr.inputs["Value"])

    # Connect to output
    links.new(store_attr.outputs["Geometry"], output_node.inputs[0])


def create_edge_crease_detection_setup(nodes, links, input_node, output_node, parameters):
    """Detect sharp edges and creases for topology-aware effects.

    Uses Edge Angle to find areas where geometry folds sharply,
    useful for crease-aware growth or smoothing.

    Parameters:
        angle_threshold: Angle above which edge is considered sharp (radians, default: 0.5)
        store_attribute: Name to store result (default: "edge_sharpness")
    """
    angle_threshold = parameters.get("angle_threshold", 0.5)
    attribute_name = parameters.get("store_attribute", "edge_sharpness")

    # Edge angle detection
    edge_angle = nodes.new("GeometryNodeInputMeshEdgeAngle")
    edge_angle.location = (0, -100)

    # Map angle to 0-1 range based on threshold
    map_range = nodes.new("ShaderNodeMapRange")
    map_range.location = (200, -100)
    map_range.inputs["From Min"].default_value = 0.0
    map_range.inputs["From Max"].default_value = angle_threshold
    map_range.inputs["To Min"].default_value = 0.0
    map_range.inputs["To Max"].default_value = 1.0
    map_range.clamp = True
    links.new(edge_angle.outputs["Unsigned Angle"], map_range.inputs["Value"])

    # Store as attribute
    store_attr = nodes.new("GeometryNodeStoreNamedAttribute")
    store_attr.location = (400, 0)
    store_attr.data_type = "FLOAT"
    store_attr.domain = "POINT"
    store_attr.inputs["Name"].default_value = attribute_name
    links.new(input_node.outputs[0], store_attr.inputs["Geometry"])
    links.new(map_range.outputs["Result"], store_attr.inputs["Value"])

    # Connect to output
    links.new(store_attr.outputs["Geometry"], output_node.inputs[0])


def create_organic_mutation_setup(nodes, links, input_node, output_node, parameters):
    """Complete organic mutation/growth system.

    Combines proximity masking, Voronoi displacement, attribute blur,
    and data export to shaders for a full procedural mutation workflow.

    This is the "data-driven modeling" approach where curve data drives
    physical displacement which drives shader masking.

    Parameters:
        target_object: Object defining mutation area (curve or mesh)
        max_distance: Influence radius from target (default: 2.0)
        subdivision_level: Mesh subdivision for detail (default: 2)
        displacement_strength: Max displacement amount (default: 0.3)
        voronoi_scale: Scale of cellular pattern (default: 5.0)
        voronoi_detail_scale: Scale of detail layer (default: 15.0)
        blur_iterations: Smoothing passes (default: 5)
        use_edge_smoothing: Smooth sharp creases (default: True)
        mutation_attribute: Main output attribute name (default: "mutation_intensity")
    """
    target_object = parameters.get("target_object")
    max_distance = parameters.get("max_distance", 2.0)
    subdivision_level = parameters.get("subdivision_level", 2)
    displacement_strength = parameters.get("displacement_strength", 0.3)
    voronoi_scale = parameters.get("voronoi_scale", 5.0)
    voronoi_detail = parameters.get("voronoi_detail_scale", 15.0)
    blur_iterations = parameters.get("blur_iterations", 5)
    use_edge_smoothing = parameters.get("use_edge_smoothing", True)
    mutation_attr = parameters.get("mutation_attribute", "mutation_intensity")

    x_offset = 0

    # ===== STAGE 1: Subdivide for Detail =====
    subdivide = nodes.new("GeometryNodeSubdivideMesh")
    subdivide.location = (x_offset, 0)
    subdivide.inputs["Level"].default_value = subdivision_level
    links.new(input_node.outputs[0], subdivide.inputs["Mesh"])
    x_offset += 200

    # ===== STAGE 2: Proximity Mask =====
    # Without a target the distance is 0 everywhere, so the whole mesh mutates.
    proximity = _target_proximity(nodes, links, target_object, x_offset)

    # Map distance to influence (closer = higher)
    map_dist = nodes.new("ShaderNodeMapRange")
    map_dist.location = (x_offset + 200, -200)
    map_dist.inputs["From Min"].default_value = 0.0
    map_dist.inputs["From Max"].default_value = max_distance
    map_dist.inputs["To Min"].default_value = 1.0
    map_dist.inputs["To Max"].default_value = 0.0
    map_dist.clamp = True
    links.new(proximity.outputs["Distance"], map_dist.inputs["Value"])

    # Smooth falloff (power curve)
    smooth_falloff = nodes.new("ShaderNodeMath")
    smooth_falloff.location = (x_offset + 400, -200)
    smooth_falloff.operation = "POWER"
    smooth_falloff.inputs[1].default_value = 2.0
    links.new(map_dist.outputs["Result"], smooth_falloff.inputs[0])
    x_offset += 600

    # ===== STAGE 3: Voronoi Displacement (Multi-Scale) =====
    position = nodes.new("GeometryNodeInputPosition")
    position.location = (x_offset - 200, -400)

    normal = nodes.new("GeometryNodeInputNormal")
    normal.location = (x_offset - 200, -500)

    # Large-scale Voronoi (macro lumps)
    voronoi_macro = nodes.new("ShaderNodeTexVoronoi")
    voronoi_macro.location = (x_offset, -400)
    voronoi_macro.feature = "DISTANCE_TO_EDGE"
    voronoi_macro.inputs["Scale"].default_value = voronoi_scale
    links.new(position.outputs["Position"], voronoi_macro.inputs["Vector"])

    # Small-scale Voronoi (micro detail)
    voronoi_micro = nodes.new("ShaderNodeTexVoronoi")
    voronoi_micro.location = (x_offset, -550)
    voronoi_micro.feature = "F1"
    voronoi_micro.inputs["Scale"].default_value = voronoi_detail
    links.new(position.outputs["Position"], voronoi_micro.inputs["Vector"])

    # Combine scales
    add_voronoi = nodes.new("ShaderNodeMath")
    add_voronoi.location = (x_offset + 200, -450)
    add_voronoi.operation = "ADD"
    links.new(voronoi_macro.outputs["Distance"], add_voronoi.inputs[0])
    links.new(voronoi_micro.outputs["Distance"], add_voronoi.inputs[1])

    # Multiply by mask
    mask_voronoi = nodes.new("ShaderNodeMath")
    mask_voronoi.location = (x_offset + 400, -350)
    mask_voronoi.operation = "MULTIPLY"
    links.new(smooth_falloff.outputs["Value"], mask_voronoi.inputs[0])
    links.new(add_voronoi.outputs["Value"], mask_voronoi.inputs[1])

    # Power for more lumpy feel
    power_lumps = nodes.new("ShaderNodeMath")
    power_lumps.location = (x_offset + 600, -350)
    power_lumps.operation = "POWER"
    power_lumps.inputs[1].default_value = 1.5
    links.new(mask_voronoi.outputs["Value"], power_lumps.inputs[0])

    # Scale by strength
    scale_disp = nodes.new("ShaderNodeMath")
    scale_disp.location = (x_offset + 800, -350)
    scale_disp.operation = "MULTIPLY"
    scale_disp.inputs[1].default_value = displacement_strength
    links.new(power_lumps.outputs["Value"], scale_disp.inputs[0])
    x_offset += 1000

    # Displacement vector
    disp_vector = nodes.new("ShaderNodeVectorMath")
    disp_vector.location = (x_offset, -400)
    disp_vector.operation = "SCALE"
    links.new(normal.outputs["Normal"], disp_vector.inputs[0])
    links.new(scale_disp.outputs["Value"], disp_vector.inputs["Scale"])

    # Set position
    set_position = nodes.new("GeometryNodeSetPosition")
    set_position.location = (x_offset + 200, 0)
    links.new(subdivide.outputs["Mesh"], set_position.inputs["Geometry"])
    links.new(disp_vector.outputs["Vector"], set_position.inputs["Offset"])
    x_offset += 400

    # ===== STAGE 4: Blur for Organic Flow =====
    # Store raw mutation value first
    store_raw = nodes.new("GeometryNodeStoreNamedAttribute")
    store_raw.location = (x_offset, 0)
    store_raw.data_type = "FLOAT"
    store_raw.domain = "POINT"
    store_raw.inputs["Name"].default_value = f"{mutation_attr}_raw"
    links.new(set_position.outputs["Geometry"], store_raw.inputs["Geometry"])
    links.new(smooth_falloff.outputs["Value"], store_raw.inputs["Value"])

    # Read it back for blurring
    read_raw = nodes.new("GeometryNodeInputNamedAttribute")
    read_raw.location = (x_offset + 200, -200)
    read_raw.data_type = "FLOAT"
    read_raw.inputs["Name"].default_value = f"{mutation_attr}_raw"

    # Blur the attribute
    blur = nodes.new("GeometryNodeBlurAttribute")
    blur.location = (x_offset + 400, -200)
    blur.data_type = "FLOAT"
    blur.inputs["Iterations"].default_value = blur_iterations
    links.new(read_raw.outputs["Attribute"], blur.inputs["Value"])
    x_offset += 600

    # ===== STAGE 5: Edge Smoothing (Optional) =====
    current_geo = store_raw.outputs["Geometry"]

    if use_edge_smoothing:
        # Detect sharp edges
        edge_angle = nodes.new("GeometryNodeInputMeshEdgeAngle")
        edge_angle.location = (x_offset, -300)

        # Map to smoothing weight
        edge_map = nodes.new("ShaderNodeMapRange")
        edge_map.location = (x_offset + 200, -300)
        edge_map.inputs["From Min"].default_value = 0.3
        edge_map.inputs["From Max"].default_value = 1.0
        edge_map.inputs["To Min"].default_value = 0.0
        edge_map.inputs["To Max"].default_value = 1.0
        edge_map.clamp = True
        links.new(edge_angle.outputs["Unsigned Angle"], edge_map.inputs["Value"])

        # Apply position blur to smooth edges
        blur_pos = nodes.new("GeometryNodeBlurAttribute")
        blur_pos.location = (x_offset + 400, -100)
        blur_pos.data_type = "FLOAT_VECTOR"
        blur_pos.inputs["Iterations"].default_value = 2

        # Get position and blur it weighted by edge sharpness
        pos_attr = nodes.new("GeometryNodeInputPosition")
        pos_attr.location = (x_offset + 200, -150)
        links.new(pos_attr.outputs["Position"], blur_pos.inputs["Value"])
        links.new(edge_map.outputs["Result"], blur_pos.inputs["Weight"])
        smooth_position = nodes.new("GeometryNodeSetPosition")
        smooth_position.location = (x_offset + 500, 0)
        links.new(current_geo, smooth_position.inputs["Geometry"])
        links.new(blur_pos.outputs["Value"], smooth_position.inputs["Position"])
        current_geo = smooth_position.outputs["Geometry"]
        x_offset += 600

    # ===== STAGE 6: Store Final Attribute for Shader =====
    store_final = nodes.new("GeometryNodeStoreNamedAttribute")
    store_final.location = (x_offset, 0)
    store_final.data_type = "FLOAT"
    store_final.domain = "POINT"
    store_final.inputs["Name"].default_value = mutation_attr
    links.new(current_geo, store_final.inputs["Geometry"])
    links.new(blur.outputs["Value"], store_final.inputs["Value"])

    # Connect to output
    links.new(store_final.outputs["Geometry"], output_node.inputs[0])


def create_attribute_material(obj, parameters, attribute_name):
    """Create a material that reads geometry node attributes.

    Creates a shader setup that reads named attributes from geometry nodes
    and uses them to drive color, subsurface scattering, and bump mapping.

    Parameters:
        base_color: Base skin color (default: [0.8, 0.6, 0.5])
        mutation_color: Mutated tissue color (default: [0.5, 0.2, 0.3])
        use_subsurface: Enable subsurface scattering (default: True)
        subsurface_radius: SSS radius (default: [0.1, 0.05, 0.02])
        use_bump: Add bump mapping from attribute (default: True)
        bump_strength: Bump intensity (default: 0.1)
    """
    base_color = rgba(parameters.get("base_color"), [0.8, 0.6, 0.5])
    mutation_color = rgba(parameters.get("mutation_color"), [0.5, 0.2, 0.3])
    use_subsurface = parameters.get("use_subsurface", True)
    subsurface_radius = parameters.get("subsurface_radius", [0.1, 0.05, 0.02])
    use_bump = parameters.get("use_bump", True)
    bump_strength = parameters.get("bump_strength", 0.1)

    # Create material
    mat_name = f"{obj.name}_AttributeMaterial"
    mat = bpy.data.materials.new(name=mat_name)
    mat.use_nodes = True

    nodes = mat.node_tree.nodes
    links = mat.node_tree.links
    nodes.clear()

    # Output node
    output = nodes.new("ShaderNodeOutputMaterial")
    output.location = (800, 0)

    # Principled BSDF
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (500, 0)

    # Read attribute from geometry nodes
    attr_node = nodes.new("ShaderNodeAttribute")
    attr_node.location = (-200, 0)
    attr_node.attribute_name = attribute_name

    # Color ramp for base -> mutation transition
    color_ramp = nodes.new("ShaderNodeValToRGB")
    color_ramp.location = (100, 100)
    color_ramp.color_ramp.elements[0].position = 0.0
    color_ramp.color_ramp.elements[0].color = base_color
    color_ramp.color_ramp.elements[1].position = 1.0
    color_ramp.color_ramp.elements[1].color = mutation_color
    links.new(attr_node.outputs["Fac"], color_ramp.inputs["Fac"])
    links.new(color_ramp.outputs["Color"], bsdf.inputs["Base Color"])

    # Subsurface scattering for fleshy look
    if use_subsurface:
        # SSS weight from attribute (more mutation = more SSS)
        sss_ramp = nodes.new("ShaderNodeValToRGB")
        sss_ramp.location = (100, -100)
        sss_ramp.color_ramp.elements[0].position = 0.0
        sss_ramp.color_ramp.elements[0].color = (0.1, 0.1, 0.1, 1.0)
        sss_ramp.color_ramp.elements[1].position = 1.0
        sss_ramp.color_ramp.elements[1].color = (0.5, 0.5, 0.5, 1.0)
        links.new(attr_node.outputs["Fac"], sss_ramp.inputs["Fac"])

        links.new(sss_ramp.outputs["Color"], bsdf.inputs["Subsurface Weight"])
        bsdf.inputs["Subsurface Radius"].default_value = subsurface_radius
        bsdf.inputs["Subsurface Scale"].default_value = 0.1

    # Bump mapping from attribute
    if use_bump:
        bump = nodes.new("ShaderNodeBump")
        bump.location = (300, -200)
        bump.inputs["Strength"].default_value = bump_strength
        links.new(attr_node.outputs["Fac"], bump.inputs["Height"])
        links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    # Roughness variation
    rough_ramp = nodes.new("ShaderNodeValToRGB")
    rough_ramp.location = (100, -300)
    rough_ramp.color_ramp.elements[0].position = 0.0
    rough_ramp.color_ramp.elements[0].color = (0.4, 0.4, 0.4, 1.0)
    rough_ramp.color_ramp.elements[1].position = 1.0
    rough_ramp.color_ramp.elements[1].color = (0.7, 0.7, 0.7, 1.0)
    links.new(attr_node.outputs["Fac"], rough_ramp.inputs["Fac"])
    links.new(rough_ramp.outputs["Color"], bsdf.inputs["Roughness"])

    # Connect to output
    links.new(bsdf.outputs["BSDF"], output.inputs["Surface"])

    # Assign to object
    if obj.data.materials:
        obj.data.materials[0] = mat
    else:
        obj.data.materials.append(mat)

    return mat


def create_custom_setup(nodes, links, input_node, output_node, parameters):
    """Create custom node setup based on parameters."""

    # This is a flexible setup for advanced users
    subdivision_level = parameters.get("subdivision_level", 2)
    noise_scale = parameters.get("noise_scale", 5.0)
    noise_detail = parameters.get("noise_detail", 2.0)
    displacement_strength = parameters.get("displacement_strength", 0.3)

    # Subdivision
    subdivide = nodes.new("GeometryNodeSubdivideMesh")
    subdivide.location = (0, 0)
    subdivide.inputs["Level"].default_value = subdivision_level

    # Position for noise
    position = nodes.new("GeometryNodeInputPosition")
    position.location = (-200, -200)

    # Noise texture for displacement
    noise = nodes.new("ShaderNodeTexNoise")
    noise.location = (0, -200)
    noise.inputs["Scale"].default_value = noise_scale
    noise.inputs["Detail"].default_value = noise_detail
    links.new(position.outputs["Position"], noise.inputs["Vector"])

    # Normal node
    normal = nodes.new("GeometryNodeInputNormal")
    normal.location = (0, -350)

    # Vector math for displacement direction
    vector_multiply = nodes.new("ShaderNodeVectorMath")
    vector_multiply.location = (200, -200)
    vector_multiply.operation = "SCALE"
    links.new(normal.outputs["Normal"], vector_multiply.inputs[0])
    links.new(noise.outputs["Fac"], vector_multiply.inputs["Scale"])

    # Scale by strength
    strength_multiply = nodes.new("ShaderNodeVectorMath")
    strength_multiply.location = (350, -200)
    strength_multiply.operation = "SCALE"
    strength_multiply.inputs["Scale"].default_value = displacement_strength
    links.new(vector_multiply.outputs["Vector"], strength_multiply.inputs[0])

    # Set position for displacement
    set_position = nodes.new("GeometryNodeSetPosition")
    set_position.location = (200, 0)

    # Connect nodes
    links.new(input_node.outputs[0], subdivide.inputs["Mesh"])
    links.new(subdivide.outputs["Mesh"], set_position.inputs["Geometry"])
    links.new(strength_multiply.outputs["Vector"], set_position.inputs["Offset"])
    links.new(set_position.outputs["Geometry"], output_node.inputs[0])


SETUPS = {
    "scatter": create_scatter_setup,
    "array": create_array_setup,
    "grid": create_grid_setup,
    "curve": create_curve_setup,
    "spiral": create_spiral_setup,
    "volume": create_volume_setup,
    "wave_deform": create_wave_deform_setup,
    "twist": create_twist_setup,
    "noise_displace": create_noise_displace_setup,
    "extrude": create_extrude_setup,
    "voronoi_scatter": create_voronoi_scatter_setup,
    "mesh_to_points": create_mesh_to_points_setup,
    "crystal_scatter": create_crystal_scatter_setup,
    "crystal_cluster": create_crystal_cluster_setup,
    "custom": create_custom_setup,
    "proximity_mask": create_proximity_mask_setup,
    "blur_attribute": create_blur_attribute_setup,
    "map_range_displacement": create_map_range_displacement_setup,
    "edge_crease_detection": create_edge_crease_detection_setup,
    "organic_mutation": create_organic_mutation_setup,
}

# Setups that write an attribute: (parameter naming it, default name).
OUTPUT_ATTRIBUTES = {
    "proximity_mask": ("store_attribute", "proximity_mask"),
    "blur_attribute": ("output_attribute", "blurred_mask"),
    "map_range_displacement": ("store_attribute", "displacement_amount"),
    "edge_crease_detection": ("store_attribute", "edge_sharpness"),
    "organic_mutation": ("mutation_attribute", "mutation_intensity"),
}


def main():
    """Dispatch the requested operation (see mcp_common.run)."""
    run({"create_geometry_nodes": project_operation(create_geometry_nodes)})


if __name__ == "__main__":
    main()
