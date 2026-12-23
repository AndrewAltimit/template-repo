#!/usr/bin/env python3
"""Blender physics simulation script."""

import os
from pathlib import Path
import shutil
import sys
import uuid

import bpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from mcp_common import (  # noqa: E402  pylint: disable=wrong-import-position
    ScriptError,
    fluid_cache_directory,
    fluid_cache_root,
    open_project,
    require_object,
    run,
    save_project,
    set_fluid_cache,
    update_status,
)

# Every fluid bake gets its own directory, marked so that only these are deleted.
BAKE_PREFIX = "bake_"
BAKE_MARKER = ".mcp_blender_bake"


def setup_physics(args, _job_id):  # noqa: C901
    """Add rigid body, soft body, cloth or fluid (liquid flow) physics to an object."""
    open_project(args.get("project"))
    object_name = args.get("object_name")
    physics_type = args.get("physics_type")
    settings = args.get("settings") or {}
    obj = require_object(object_name)
    if obj.type != "MESH":
        raise ScriptError(f"Physics can only be added to meshes; '{object_name}' is a {obj.type}")

    for other in bpy.context.selected_objects:
        other.select_set(False)
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    result = {"success": True, "object": obj.name, "physics_type": physics_type}

    if physics_type == "rigid_body":
        if obj.rigid_body is None:
            bpy.ops.rigidbody.object_add()
        rb = obj.rigid_body
        rb.type = str(settings.get("rigid_body_type", "ACTIVE")).upper()
        rb.mass = float(settings.get("mass", 1.0))
        rb.friction = float(settings.get("friction", 0.5))
        rb.restitution = float(settings.get("bounce", 0.0))
        rb.collision_shape = str(settings.get("collision_shape", "CONVEX_HULL")).upper()

    elif physics_type == "soft_body":
        obj.modifiers.new(name="Softbody", type="SOFT_BODY")
        sb = obj.soft_body
        sb.mass = float(settings.get("mass", 1.0))
        sb.friction = float(settings.get("friction", 0.5))
        sb.speed = 1.0
        sb.goal_spring = 0.5
        sb.goal_friction = 0.5

    elif physics_type == "cloth":
        modifier = obj.modifiers.new(name="Cloth", type="CLOTH")
        cloth = modifier.settings
        cloth.quality = int(settings.get("quality", 10))
        cloth.mass = float(settings.get("mass", 0.3))
        cloth.air_damping = float(settings.get("air_damping", 1.0))
        modifier.collision_settings.use_collision = True
        modifier.collision_settings.distance_min = 0.015

    elif physics_type == "fluid":
        if not bpy.app.build_options.fluid:
            raise ScriptError("This Blender build has no fluid simulation support")
        modifier = next((m for m in obj.modifiers if m.type == "FLUID"), None)
        if modifier is None:
            modifier = obj.modifiers.new(name="Fluid", type="FLUID")
        elif modifier.fluid_type == "DOMAIN":
            raise ScriptError(f"'{object_name}' is already a fluid domain")
        modifier.fluid_type = "FLOW"
        flow = modifier.flow_settings
        flow.flow_type = "LIQUID"
        flow.flow_behavior = str(settings.get("flow_behavior", "INFLOW")).upper()
        flow.use_initial_velocity = True
        flow.velocity_factor = float(settings.get("velocity", 1.0))

        domain_name = settings.get("domain", "FluidDomain")
        domain = bpy.data.objects.get(domain_name)
        if domain is not None:
            existing = _domain_settings(domain)
            if existing is None or existing.domain_type != "LIQUID":
                raise ScriptError(f"'{domain_name}' exists but is not a liquid domain")
        else:
            bpy.ops.mesh.primitive_cube_add(size=10, location=(0, 0, 0))
            domain = bpy.context.active_object
            domain.name = domain_name
            domain.display_type = "WIRE"
            domain_mod = domain.modifiers.new(name="Fluid", type="FLUID")
            domain_mod.fluid_type = "DOMAIN"
            domain_settings = domain_mod.domain_settings
            domain_settings.domain_type = "LIQUID"
            domain_settings.resolution_max = int(settings.get("resolution", 64))
            domain_settings.use_adaptive_timesteps = True
            set_fluid_cache(domain, domain_settings)
        result["domain"] = domain.name

    else:
        raise ScriptError(f"Unknown physics type '{physics_type}' (rigid_body, soft_body, cloth, fluid)")

    save_project()
    return result


def _domain_settings(obj):
    """Fluid domain settings of ``obj``, or None when it is not a domain."""
    for modifier in obj.modifiers:
        if modifier.type == "FLUID" and modifier.fluid_type == "DOMAIN":
            return modifier.domain_settings
    return None


def _remove_stale_bakes():
    """Delete fluid bakes of this project that the saved .blend does not use.

    Those are replaced bakes and what failed, cancelled or killed ones left.
    Call this only while the open file matches the one on disk. Only directories
    carrying our marker are touched, never a bake made by hand in Blender.
    """
    used = set()
    for obj in bpy.data.objects:
        settings = _domain_settings(obj)
        if settings is not None:
            used.add(os.path.realpath(bpy.path.abspath(settings.cache_directory, library=obj.library)))
    root = Path(bpy.path.abspath(fluid_cache_root()))
    for marker in list(root.glob(f"*/{BAKE_PREFIX}*/{BAKE_MARKER}")):
        directory = marker.parent
        if not directory.is_symlink() and os.path.realpath(directory) not in used:
            shutil.rmtree(directory, ignore_errors=True)


def _use_new_fluid_cache(domain, settings):
    """Point a domain at a new, empty cache directory and forget its earlier bake.

    The earlier files stay until the project is saved with the new ones: the
    .blend on disk still refers to them if this bake does not finish.
    ``bpy.ops.fluid.free_all`` is not usable here: it returns while a thread is
    still freeing the cache, and baking meanwhile crashes Blender at random.
    """
    cache = f"{fluid_cache_directory(domain)}/{BAKE_PREFIX}{uuid.uuid4().hex[:12]}"
    directory = Path(bpy.path.abspath(cache))
    directory.mkdir(parents=True)
    (directory / BAKE_MARKER).touch()
    # Directory first: assigning the type deletes the files in the current one.
    settings.cache_directory = cache
    settings.cache_type = "REPLAY"  # switching the type clears the "baked" flags
    settings.cache_type = "ALL"
    if settings.has_cache_baked_any:
        raise ScriptError("could not discard the earlier bake")


def _bake_fluid_domain(name, start, end):
    """Bake one fluid domain and save the project."""
    scene = bpy.context.scene
    scene.frame_start = start
    scene.frame_end = end
    domain = bpy.data.objects[name]
    settings = _domain_settings(domain)
    _use_new_fluid_cache(domain, settings)
    settings.cache_frame_start = start
    settings.cache_frame_end = end
    with bpy.context.temp_override(object=domain, active_object=domain):
        bpy.ops.fluid.bake_all()
    if not settings.has_cache_baked_data:
        raise ScriptError("Blender did not bake it")
    save_project()


def _point_caches(scene):
    """``(label, object name, owner of the point cache)`` for everything ``ptcache.bake_all`` simulates."""
    caches = []
    if scene.rigidbody_world is not None and any(obj.rigid_body for obj in scene.objects):
        caches.append(("rigid_body", "scene", scene.rigidbody_world))
    for obj in scene.objects:
        for modifier in obj.modifiers:
            if modifier.type in ("CLOTH", "SOFT_BODY"):
                caches.append((modifier.type.lower(), obj.name, modifier))
        for psys in obj.particle_systems:
            if psys.settings.type == "HAIR":
                if psys.use_hair_dynamics:
                    caches.append(("hair", obj.name, psys))
            elif psys.settings.physics_type not in ("NO", "KEYED"):  # those have nothing to simulate
                caches.append(("particles", obj.name, psys))
    return caches


def _is_cached(label, cache):
    """True if ``ptcache.bake_all`` stored this simulation.

    It stores the frames of dynamic hair, and they are saved with the project,
    but never flags them as baked. (Baking hair on its own sets the flag, but
    then Blender stops drawing the strands.)
    """
    if label == "hair":
        return not cache.info.startswith("0 ")
    return cache.is_baked


def _bake_point_caches(caches, start, end):
    """Bake ``caches``; returns ``(baked labels, descriptions of those that failed)``."""
    bpy.ops.ptcache.free_bake_all()
    for _, _, owner in caches:
        owner.point_cache.frame_start = start
        owner.point_cache.frame_end = end
    bpy.ops.ptcache.bake_all(bake=True)
    baked, failed = set(), []
    for label, name, owner in caches:
        if _is_cached(label, owner.point_cache):
            baked.add(label)
        else:
            failed.append(f"{label} of '{name}'")
    return sorted(baked), failed


def bake_simulation(args, job_id):
    """Bake every point cache (rigid/soft body, cloth, particles, hair) and fluid domain.

    The project is saved after the point caches and after each fluid domain, so
    a later failure or cancellation does not lose them. What could not be baked
    is reported as a warning, or as an error when nothing was baked.
    """
    project = args.get("project")
    open_project(project)
    scene = bpy.context.scene
    start = int(args.get("start_frame", scene.frame_start))
    end = int(args.get("end_frame", scene.frame_end))
    if end < start:
        raise ScriptError(f"end_frame ({end}) must be >= start_frame ({start})")
    scene.frame_start = start
    scene.frame_end = end

    caches = _point_caches(scene)
    domains = [obj.name for obj in scene.objects if _domain_settings(obj) is not None]
    if not caches and not domains:
        raise ScriptError("Nothing to bake: no rigid body, soft body, cloth, simulated particles or fluid domain in the scene")
    _remove_stale_bakes()

    baked, failed = [], []
    if caches:
        update_status(job_id, "RUNNING", 10, "Baking point caches")
        baked, failed = _bake_point_caches(caches, start, end)
        if baked:
            save_project()

    for index, name in enumerate(domains):
        update_status(job_id, "RUNNING", 50 + int(40 * index / len(domains)), f"Baking fluid domain {name}")
        try:
            _bake_fluid_domain(name, start, end)
            baked.append(f"fluid:{name}")
        except (OSError, RuntimeError, ScriptError) as exc:
            failed.append(f"fluid domain '{name}' ({str(exc).strip()})")
            open_project(project)  # back to the last save, which has the domain's earlier bake
        _remove_stale_bakes()

    if not baked:
        raise ScriptError(f"Blender did not bake: {', '.join(failed)}")
    update_status(job_id, "COMPLETED", 100, "Simulation baked")
    result = {"baked": baked, "frame_range": [start, end]}
    if failed:
        result["warning"] = f"Not baked: {', '.join(failed)}"
    return result


def main():
    """Dispatch the requested operation (see mcp_common.run)."""
    run(
        {
            "setup_physics": setup_physics,
            "bake_simulation": bake_simulation,
        }
    )


if __name__ == "__main__":
    main()
