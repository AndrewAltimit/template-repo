#!/usr/bin/env python3
"""Particle system tools for Blender."""

import os
import sys

import bmesh
import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from mcp_common import (  # noqa: E402  pylint: disable=wrong-import-position
    ScriptError,
    add_smoke_material,
    project_operation,
    require_object,
    run,
    set_fluid_cache,
)


def add_particle_system(args):
    """Add an emitter (or hair) particle system to an object."""
    object_name = args["object_name"]
    particle_type = str(args.get("particle_type", "EMITTER")).upper()
    settings = args.get("settings") or {}
    count = int(settings.get("count", args.get("count", 1000)))
    if particle_type not in ("EMITTER", "HAIR"):
        raise ScriptError(f"Unknown particle_type '{particle_type}' (use emitter or hair)")

    obj = require_object(object_name)
    if obj.type != "MESH":
        raise ScriptError(f"Particles need a mesh emitter; '{object_name}' is a {obj.type}")

    if particle_type == "HAIR":
        return _add_hair_system(obj, count, settings)

    particle_name = f"ParticleSystem_{len(obj.particle_systems)}"
    obj.modifiers.new(particle_name, "PARTICLE_SYSTEM")
    psys = obj.particle_systems[-1]
    pset = psys.settings

    pset.type = "EMITTER"
    pset.count = count
    # End first: Blender clamps the start frame to the current end frame.
    pset.frame_end = settings.get("frame_end", 200)
    pset.frame_start = settings.get("frame_start", 1)
    pset.lifetime = settings.get("lifetime", 50)
    pset.emit_from = settings.get("emit_from", "FACE")

    physics_type = str(settings.get("physics_type", "NEWTONIAN")).upper()
    if physics_type in ("NEWTONIAN", "NEWTON"):
        pset.physics_type = "NEWTON"
        pset.mass = settings.get("mass", 1.0)
        pset.normal_factor = settings.get("velocity", 2.0)
        pset.factor_random = settings.get("velocity_random", 0.5)
        pset.effector_weights.gravity = settings.get("gravity", 1.0)
        pset.drag_factor = settings.get("drag", 0.0)
        pset.brownian_factor = settings.get("brownian", 0.0)
    elif physics_type == "FLUID":
        pset.physics_type = "FLUID"
        pset.fluid.solver = "CLASSICAL"
        pset.fluid.stiffness = settings.get("stiffness", 1.0)
        pset.fluid.linear_viscosity = settings.get("viscosity", 1.0)
        pset.fluid.buoyancy = settings.get("buoyancy", 0.0)
    elif physics_type == "NO":
        pset.physics_type = "NO"
    else:
        raise ScriptError(f"Unknown physics_type '{physics_type}' (NEWTONIAN, FLUID, NO)")

    pset.particle_size = settings.get("size", 0.05)
    pset.size_random = settings.get("size_random", 0.0)
    pset.render_type = str(settings.get("render_type", "HALO")).upper()
    if pset.render_type == "OBJECT":
        render_object = settings.get("render_object")
        if not render_object or render_object not in bpy.data.objects:
            raise ScriptError(f"render_object '{render_object}' not found")
        pset.instance_object = bpy.data.objects[render_object]

    return {"success": True, "particle_system": psys.name, "count": pset.count}


def _add_hair_system(obj, count, settings):
    """Add a hair particle system to a mesh."""
    obj.modifiers.new(f"HairSystem_{len(obj.particle_systems)}", "PARTICLE_SYSTEM")
    psys = obj.particle_systems[-1]
    pset = psys.settings

    pset.type = "HAIR"
    pset.count = count
    pset.hair_length = settings.get("length", 0.25)
    pset.hair_step = settings.get("segments", 5)

    # Dynamics are a cloth simulation owned by the particle system.
    if settings.get("use_dynamics", False):
        psys.use_hair_dynamics = True
        cloth = psys.cloth.settings
        cloth.mass = settings.get("mass", 0.3)
        cloth.bending_stiffness = settings.get("stiffness", 0.5)
        cloth.bending_damping = settings.get("damping", 0.5)

    # Children
    if settings.get("use_children", True):
        pset.child_type = "INTERPOLATED"
        pset.child_percent = settings.get("children_count", 10)
        pset.rendered_child_count = settings.get("rendered_children", 100)
        pset.child_radius = settings.get("child_radius", 0.2)

    # Hair shape
    pset.use_hair_bspline = True
    pset.render_step = 3

    return {"success": True, "particle_system": psys.name, "hair_system": psys.name, "count": pset.count}


def _add_smoke_domain(domain_name, size, location, resolution):
    """Add a gas fluid domain box; returns ``(object, domain settings)``."""
    mesh = bpy.data.meshes.new(domain_name)
    domain = bpy.data.objects.new(domain_name, mesh)
    bpy.context.scene.collection.objects.link(domain)
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bm.to_mesh(mesh)
    bm.free()
    domain.location = location
    domain.scale = size
    domain.display_type = "WIRE"

    modifier = domain.modifiers.new("Fluid", "FLUID")
    modifier.fluid_type = "DOMAIN"
    domain_settings = modifier.domain_settings
    domain_settings.domain_type = "GAS"
    domain_settings.resolution_max = resolution
    domain_settings.use_adaptive_domain = True
    domain_settings.cache_frame_start = 1
    domain_settings.cache_frame_end = 250
    set_fluid_cache(domain, domain_settings)

    return domain, domain_settings


def add_smoke_simulation(args):
    """Turn an object into a smoke/fire emitter inside a new gas domain."""
    object_name = args["object_name"]
    smoke_type = str(args.get("smoke_type", "smoke")).upper()
    settings = args.get("settings") or {}
    flow_type = {"SMOKE": "SMOKE", "FIRE": "FIRE", "BOTH": "BOTH"}.get(smoke_type)
    if flow_type is None:
        raise ScriptError(f"Unknown smoke_type '{smoke_type}' (smoke, fire, both)")
    if not bpy.app.build_options.fluid:
        raise ScriptError("This Blender build has no fluid simulation support")

    obj = require_object(object_name)
    if obj.type != "MESH":
        raise ScriptError(f"Smoke emitters must be meshes; '{object_name}' is a {obj.type}")

    flow_mod = next((m for m in obj.modifiers if m.type == "FLUID"), None)
    if flow_mod is None:
        flow_mod = obj.modifiers.new("Fluid", "FLUID")
    elif flow_mod.fluid_type == "DOMAIN":
        raise ScriptError(f"'{object_name}' is already a fluid domain")
    flow_mod.fluid_type = "FLOW"
    flow = flow_mod.flow_settings
    flow.flow_type = flow_type
    flow.flow_behavior = "INFLOW"
    flow.density = settings.get("density", 1.0)
    flow.temperature = settings.get("temperature", 1.0)
    if flow_type in ("FIRE", "BOTH"):
        flow.fuel_amount = settings.get("fuel", 1.0)
    if "color" in settings:
        flow.smoke_color = settings["color"][:3]

    # Domain: a box around the emitter, taller than wide so the plume can rise.
    size = settings.get("domain_size")
    dims = obj.dimensions
    if size is None:
        size = [max(dims.x * 3, 2.0), max(dims.y * 3, 2.0), max(dims.z * 6, 4.0)]
    center = obj.matrix_world.translation
    location = settings.get("domain_location") or [center.x, center.y, center.z + size[2] / 2 - dims.z]
    fire = flow_type in ("FIRE", "BOTH")
    domain, domain_settings = _add_smoke_domain(
        settings.get("domain_name", f"{obj.name}_SmokeDomain"), size, location, int(settings.get("resolution", 32))
    )
    add_smoke_material(domain, fire)
    domain_settings.use_noise = bool(settings.get("use_noise", fire))
    if bpy.app.build_options.openvdb:
        domain_settings.cache_data_format = "OPENVDB"

    return {"success": True, "emitter": obj.name, "domain": domain.name, "smoke_type": smoke_type.lower()}


def main():
    """Dispatch the requested operation (see mcp_common.run)."""
    run(
        {
            "add_particle_system": project_operation(add_particle_system),
            "add_smoke_simulation": project_operation(add_smoke_simulation),
        }
    )


if __name__ == "__main__":
    main()
