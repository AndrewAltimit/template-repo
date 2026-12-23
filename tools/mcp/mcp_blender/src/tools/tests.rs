//! Tool-level tests through the real `Tool::execute` boundary.
//!
//! The registry/validation tests need no Blender at all (they fail before a
//! process would be spawned). On Unix, an end-to-end suite drives the tools
//! against a fake `blender` shell script that speaks the same protocol as the
//! real scripts, exercising spawning, result parsing, timeouts, progress
//! polling and job cancellation without a Blender install.

use mcp_core::prelude::*;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use tempfile::TempDir;

use crate::config::Config;
use crate::server::BlenderServer;

fn server_with(base: &TempDir, extra: &[(&str, String)]) -> BlenderServer {
    let mut vars: HashMap<String, String> = HashMap::new();
    vars.insert(
        "MCP_BLENDER_BASE_DIR".into(),
        base.path().to_string_lossy().to_string(),
    );
    vars.insert(
        "BLENDER_PATH".into(),
        base.path().join("no-blender").to_string_lossy().to_string(),
    );
    for (k, v) in extra {
        vars.insert((*k).to_string(), v.clone());
    }
    BlenderServer::new(Config::from_vars(|k| vars.get(k).cloned(), false))
}

fn find(server: &BlenderServer, name: &str) -> BoxedTool {
    server
        .tools()
        .into_iter()
        .find(|t| t.name() == name)
        .unwrap_or_else(|| panic!("tool {name} missing"))
}

async fn call(server: &BlenderServer, name: &str, args: Value) -> Result<ToolResult> {
    find(server, name).execute(args).await
}

fn body(result: &ToolResult) -> Value {
    match &result.content[0] {
        Content::Text { text } => serde_json::from_str(text).expect("tool output is JSON"),
        other => panic!("unexpected content {other:?}"),
    }
}

fn invalid_message(result: Result<ToolResult>) -> String {
    match result {
        Err(MCPError::InvalidParameters(msg)) => msg,
        other => panic!("expected InvalidParameters, got {other:?}"),
    }
}

/// Tool names and required parameters of the previous release; these are
/// public API and must never change incompatibly.
const LEGACY_REQUIRED: &[(&str, &[&str])] = &[
    ("create_blender_project", &["name"]),
    ("list_projects", &[]),
    ("add_primitive_objects", &["project", "objects"]),
    ("setup_lighting", &["project", "type"]),
    ("apply_material", &["project", "object_name"]),
    ("render_image", &["project"]),
    ("render_animation", &["project"]),
    ("setup_physics", &["project", "object_name", "physics_type"]),
    ("bake_simulation", &["project"]),
    ("create_animation", &["project", "object_name", "keyframes"]),
    (
        "create_geometry_nodes",
        &["project", "object_name", "node_setup"],
    ),
    ("get_job_status", &["job_id"]),
    ("get_job_result", &["job_id"]),
    ("cancel_job", &["job_id"]),
    ("import_model", &["project", "model_path"]),
    ("export_scene", &["project", "format"]),
    ("setup_camera", &["project"]),
    ("add_camera_track", &["project", "target"]),
    ("add_modifier", &["project", "object_name", "modifier_type"]),
    ("add_particle_system", &["project", "object_name"]),
    ("add_smoke_simulation", &["project", "object_name"]),
    ("add_texture", &["project", "object_name", "texture_type"]),
    ("add_uv_map", &["project", "object_name"]),
    ("setup_compositor", &["project", "setup"]),
    ("batch_render", &["project"]),
    ("delete_objects", &["project"]),
    ("analyze_scene", &["project"]),
    ("optimize_scene", &["project", "optimization_type"]),
    ("create_curve", &["project", "name", "points"]),
    ("setup_world_environment", &["project", "environment_type"]),
    ("blender_status", &[]),
    ("quick_smoke", &["project", "object_names"]),
    ("quick_liquid", &["project", "object_names"]),
    ("quick_explode", &["project", "object_names"]),
    ("quick_fur", &["project", "object_names"]),
    (
        "add_constraint",
        &["project", "object_name", "constraint_type"],
    ),
    ("create_armature", &["project", "bones"]),
    ("create_text_object", &["project", "text"]),
    ("add_advanced_primitives", &["project", "objects"]),
    ("parent_objects", &["project", "parent_name", "children"]),
    ("join_objects", &["project", "object_names", "target_name"]),
];

#[test]
fn registry_is_backward_compatible() {
    let tmp = TempDir::new().unwrap();
    let server = server_with(&tmp, &[]);
    let tools = server.tools();
    let by_name: HashMap<&str, &BoxedTool> = tools.iter().map(|t| (t.name(), t)).collect();
    assert_eq!(by_name.len(), tools.len(), "duplicate tool names");
    assert_eq!(
        tools.len(),
        LEGACY_REQUIRED.len() + 1,
        "41 legacy tools + list_jobs"
    );
    assert!(by_name.contains_key("list_jobs"));

    for (name, required) in LEGACY_REQUIRED {
        let tool = by_name
            .get(name)
            .unwrap_or_else(|| panic!("legacy tool {name} missing"));
        let schema = tool.schema();
        let actual: HashSet<&str> = schema["required"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let expected: HashSet<&str> = required.iter().copied().collect();
        assert_eq!(actual, expected, "required params of {name} changed");
    }
}

#[test]
fn schemas_are_well_formed() {
    let tmp = TempDir::new().unwrap();
    let server = server_with(&tmp, &[]);
    for tool in server.tools() {
        let schema = tool.schema();
        assert_eq!(schema["type"], "object", "{}", tool.name());
        let props = schema["properties"]
            .as_object()
            .unwrap_or_else(|| panic!("{} has no properties", tool.name()));
        if let Some(required) = schema["required"].as_array() {
            for field in required {
                let field = field.as_str().unwrap();
                assert!(
                    props.contains_key(field),
                    "{}: required '{field}' not in properties",
                    tool.name()
                );
            }
        }
        assert!(
            tool.description().len() >= 20,
            "{} description too short",
            tool.name()
        );
        assert!(
            tool.description().is_ascii(),
            "{} description must be ASCII",
            tool.name()
        );
    }
}

#[tokio::test]
async fn missing_and_mistyped_arguments_are_invalid_parameters() {
    let tmp = TempDir::new().unwrap();
    let server = server_with(&tmp, &[]);
    let msg = invalid_message(call(&server, "render_image", json!({})).await);
    assert!(msg.contains("project"), "{msg}");
    let msg = invalid_message(
        call(
            &server,
            "add_modifier",
            json!({"project": "p", "object_name": "o", "modifier_type": "EXPLODE"}),
        )
        .await,
    );
    assert!(msg.contains("SUBSURF"), "allowed values listed: {msg}");
    let msg = invalid_message(
        call(
            &server,
            "setup_camera",
            json!({"project": "p", "location": [1, 2]}),
        )
        .await,
    );
    assert!(msg.contains("length"), "{msg}");
    // Null arguments behave like an empty object.
    assert!(call(&server, "list_projects", Value::Null).await.is_ok());
}

#[tokio::test]
async fn project_references_are_confined() {
    let tmp = TempDir::new().unwrap();
    let server = server_with(&tmp, &[]);
    for bad in ["../escape", "/etc/passwd", ".hidden", "a/../../b"] {
        let msg = invalid_message(call(&server, "analyze_scene", json!({"project": bad})).await);
        assert!(!msg.is_empty());
    }
    let msg = invalid_message(call(&server, "analyze_scene", json!({"project": "missing"})).await);
    assert!(msg.contains("not found"), "{msg}");
}

#[tokio::test]
async fn project_names_are_validated_before_blender_runs() {
    let tmp = TempDir::new().unwrap();
    let server = server_with(&tmp, &[]);
    for bad in ["../x", "a/b", ".hidden", "semi;colon", ""] {
        let result = call(&server, "create_blender_project", json!({"name": bad})).await;
        assert!(
            matches!(result, Err(MCPError::InvalidParameters(_))),
            "{bad:?}"
        );
    }
    let msg = invalid_message(
        call(
            &server,
            "create_blender_project",
            json!({"name": "ok", "settings": {"resolution": [0, 10]}}),
        )
        .await,
    );
    assert!(msg.contains("resolution"), "{msg}");
}

fn make_project(tmp: &TempDir, name: &str) {
    let dir = tmp.path().join("projects");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(name), b"BLENDER-fake").unwrap();
}

#[tokio::test]
async fn existing_project_is_not_overwritten_without_flag() {
    let tmp = TempDir::new().unwrap();
    let server = server_with(&tmp, &[]);
    make_project(&tmp, "scene.blend");
    let msg =
        invalid_message(call(&server, "create_blender_project", json!({"name": "scene"})).await);
    assert!(msg.contains("overwrite"), "{msg}");
}

#[tokio::test]
async fn semantic_validation_happens_before_blender() {
    let tmp = TempDir::new().unwrap();
    let server = server_with(&tmp, &[]);
    make_project(&tmp, "p.blend");
    let cases = [
        (
            "render_animation",
            json!({"project": "p", "start_frame": 10, "end_frame": 5}),
            "end_frame",
        ),
        (
            "render_animation",
            json!({"project": "p", "start_frame": -2, "end_frame": 5}),
            "start_frame",
        ),
        (
            "bake_simulation",
            json!({"project": "p", "start_frame": -2, "end_frame": 5}),
            "start_frame",
        ),
        (
            "create_blender_project",
            json!({"name": "q", "settings": {"frame_start": 300}}),
            "end_frame",
        ),
        (
            "setup_physics",
            json!({"project": "p", "object_name": "C", "physics_type": "fluid", "settings": {"resolution": 100000}}),
            "settings.resolution",
        ),
        (
            "render_image",
            json!({"project": "p", "settings": {"samples": 0}}),
            "samples",
        ),
        (
            "setup_lighting",
            json!({"project": "p", "type": "hdri"}),
            "hdri_path",
        ),
        (
            "setup_lighting",
            json!({"project": "p", "type": "hdri", "settings": {"hdri_path": "../x.hdr"}}),
            "hdri_path",
        ),
        (
            "setup_world_environment",
            json!({"project": "p", "environment_type": "HDRI", "settings": {"hdri_path": "nope.hdr"}}),
            "not found",
        ),
        (
            "add_texture",
            json!({"project": "p", "object_name": "Cube", "texture_type": "IMAGE"}),
            "image_path",
        ),
        (
            "import_model",
            json!({"project": "p", "model_path": "missing.fbx"}),
            "not found",
        ),
        (
            "create_animation",
            json!({"project": "p", "object_name": "Cube", "keyframes": [{"frame": 1}]}),
            "location",
        ),
        (
            "create_curve",
            json!({"project": "p", "name": "c", "points": [[0, 0, 0]]}),
            "points",
        ),
        (
            "delete_objects",
            json!({"project": "p"}),
            "Nothing to delete",
        ),
        (
            "quick_fur",
            json!({"project": "p", "object_names": []}),
            "at least one",
        ),
        (
            "apply_material",
            json!({"project": "p", "object_name": "x".repeat(80)}),
            "63",
        ),
        (
            "apply_material",
            json!({"project": "p", "object_name": "Cube", "material": {"base_color": [1, 0]}}),
            "base_color",
        ),
        (
            "parent_objects",
            json!({"project": "p", "parent_name": "A", "children": ["B"], "parent_type": "BONE"}),
            "bone_name",
        ),
        (
            "add_constraint",
            json!({"project": "p", "object_name": "A", "constraint_type": "TRACK_TO"}),
            "target_object",
        ),
        (
            "batch_render",
            json!({"project": "p", "frames": []}),
            "frames",
        ),
        (
            "export_scene",
            json!({"project": "p", "format": "FBX", "filename": "../x"}),
            "invalid name",
        ),
        (
            "get_job_status",
            json!({"job_id": "not-a-uuid"}),
            "Invalid job_id",
        ),
        (
            "cancel_job",
            json!({"job_id": "00000000-0000-0000-0000-000000000000"}),
            "not found",
        ),
    ];
    for (tool, args, needle) in cases {
        let msg = invalid_message(call(&server, tool, args.clone()).await);
        assert!(
            msg.contains(needle),
            "{tool} {args}: '{msg}' should mention '{needle}'"
        );
    }
}

#[tokio::test]
async fn missing_blender_is_a_tool_error_not_a_crash() {
    let tmp = TempDir::new().unwrap();
    let server = server_with(&tmp, &[]);
    make_project(&tmp, "p.blend");
    let result = call(&server, "analyze_scene", json!({"project": "p"}))
        .await
        .unwrap();
    assert!(result.is_error);
    let body = body(&result);
    assert_eq!(body["success"], false);
    assert!(body["error"].as_str().unwrap().contains("BLENDER_PATH"));

    let status = body_of(call(&server, "blender_status", json!({})).await);
    assert_eq!(status["blender_available"], false);
    assert!(
        status["blender_error"]
            .as_str()
            .unwrap()
            .contains("BLENDER_PATH")
    );
}

fn body_of(result: Result<ToolResult>) -> Value {
    let result = result.expect("tool call succeeded");
    assert!(
        !result.is_error,
        "unexpected tool error: {:?}",
        result.content
    );
    body(&result)
}

#[tokio::test]
async fn list_projects_and_jobs_work_without_blender() {
    let tmp = TempDir::new().unwrap();
    let server = server_with(&tmp, &[]);
    make_project(&tmp, "b.blend");
    make_project(&tmp, "a.blend");
    let out = body_of(call(&server, "list_projects", json!({})).await);
    assert_eq!(out["projects"], json!(["a.blend", "b.blend"]));
    assert_eq!(out["count"], 2);
    let jobs = body_of(call(&server, "list_jobs", json!({"status": "running"})).await);
    assert_eq!(jobs["count"], 0);
}

#[tokio::test]
async fn failed_job_is_reported_by_status_and_result() {
    let tmp = TempDir::new().unwrap();
    let server = server_with(&tmp, &[]);
    make_project(&tmp, "p.blend");
    // No Blender: the job is accepted, then fails in the background.
    let started = body_of(call(&server, "render_image", json!({"project": "p"})).await);
    let job_id = started["job_id"].as_str().unwrap().to_string();
    assert!(
        started["output_path"]
            .as_str()
            .unwrap()
            .ends_with(&format!("{job_id}.png"))
    );
    let status = body_of(
        call(
            &server,
            "get_job_status",
            json!({"job_id": job_id, "wait_seconds": 10}),
        )
        .await,
    );
    assert_eq!(status["status"], "FAILED");
    assert!(status["error"].as_str().unwrap().contains("BLENDER_PATH"));
    let result = call(&server, "get_job_result", json!({"job_id": job_id}))
        .await
        .unwrap();
    assert!(result.is_error);
    let cancel = call(&server, "cancel_job", json!({"job_id": job_id}))
        .await
        .unwrap();
    assert!(cancel.is_error, "finished jobs cannot be cancelled");
}

#[cfg(unix)]
mod fake_blender {
    //! End-to-end tests against a fake `blender` executable.

    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    const FAKE: &str = r#"#!/bin/sh
if [ "$1" = "--version" ]; then echo "Blender 4.5.1 (fake)"; exit 0; fi
while [ "$#" -gt 0 ] && [ "$1" != "--" ]; do shift; done
shift
ARGS="$1"; ID="$2"
field() { sed -n "s/.*\"$1\":\"\([^\"]*\)\".*/\1/p" "$ARGS"; }
OP=$(field operation)
echo "Blender 4.5.1 (fake) running $OP"
if grep -q SLEEPME "$ARGS"; then exec sleep 30; fi
if grep -q FAILME "$ARGS"; then echo "Error: boom"; echo 'MCP_RESULT:{"success": false, "error": "Object FAILME not found"}'; exit 1; fi
if grep -q CRASHME "$ARGS"; then echo "Segmentation fault" >&2; exit 139; fi
case "$OP" in
  create_project)
    P=$(field project_path); echo fake > "$P"
    echo 'MCP_RESULT:{"success": true, "template": "basic_scene", "objects": ["Camera"]}'; exit 0;;
  apply_material|setup_lighting|add_primitives)
    if grep -q colour "$ARGS"; then echo 'MCP_RESULT:{"success": true, "ignored_settings": ["colour"]}'; exit 0; fi;;
  render_image)
    OUT=$(field output_path)
    if grep -q '"frame":99' "$ARGS"; then
      echo $$ > "$BLENDER_MCP_JOBS_DIR/$ID.pid"
      printf '{"status":"RUNNING","progress":42,"message":"half way"}' > "$BLENDER_MCP_JOBS_DIR/$ID.status"
      exec sleep 30
    fi
    mkdir -p "$(dirname "$OUT")"; echo png > "$OUT"
    echo "MCP_RESULT:{\"success\": true, \"output_path\": \"$OUT\"}"; exit 0;;
esac
echo "MCP_RESULT:{\"success\": true, \"operation\": \"$OP\", \"id\": \"$ID\"}"
"#;

    fn fake_server(tmp: &TempDir, extra: &[(&str, String)]) -> BlenderServer {
        let exe = tmp.path().join("fake-blender");
        std::fs::write(&exe, FAKE).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut vars: Vec<(&str, String)> =
            vec![("BLENDER_PATH", exe.to_string_lossy().to_string())];
        vars.extend(extra.iter().cloned());
        server_with(tmp, &vars)
    }

    #[tokio::test]
    async fn create_edit_and_status_round_trip() {
        let tmp = TempDir::new().unwrap();
        let server = fake_server(&tmp, &[]);
        let created = body_of(
            call(
                &server,
                "create_blender_project",
                json!({"name": "demo", "template": "BASIC_SCENE"}),
            )
            .await,
        );
        assert_eq!(created["project_path"], "demo.blend");
        assert!(tmp.path().join("projects/demo.blend").is_file());

        let added = body_of(
            call(
                &server,
                "add_primitive_objects",
                json!({"project": "demo.blend", "objects": [{"type": "Cube", "name": "Box"}]}),
            )
            .await,
        );
        assert_eq!(added["objects_added"], 1);

        // Absolute path echoed back from create_blender_project is accepted too.
        let full = created["full_path"].as_str().unwrap();
        body_of(call(&server, "analyze_scene", json!({"project": full})).await);

        let status = body_of(call(&server, "blender_status", json!({})).await);
        assert_eq!(status["blender_available"], true);
        assert!(status["blender_version"].as_str().unwrap().contains("fake"));

        // Temp args files are cleaned up.
        let leftovers: Vec<_> = std::fs::read_dir(tmp.path().join("temp"))
            .unwrap()
            .collect();
        assert!(leftovers.is_empty(), "temp dir not cleaned: {leftovers:?}");
    }

    #[tokio::test]
    async fn script_failures_and_crashes_become_tool_errors() {
        let tmp = TempDir::new().unwrap();
        let server = fake_server(&tmp, &[]);
        make_project(&tmp, "p.blend");
        let failed = call(
            &server,
            "add_uv_map",
            json!({"project": "p", "object_name": "FAILME"}),
        )
        .await
        .unwrap();
        assert!(failed.is_error);
        let b = body(&failed);
        assert_eq!(b["error"], "Object FAILME not found");
        assert!(
            b["blender_log"]
                .as_array()
                .unwrap()
                .iter()
                .any(|l| l == "Error: boom")
        );

        let crashed = call(
            &server,
            "add_uv_map",
            json!({"project": "p", "object_name": "CRASHME"}),
        )
        .await
        .unwrap();
        assert!(crashed.is_error);
        let msg = body(&crashed)["error"].as_str().unwrap().to_string();
        assert!(msg.contains("139") && msg.contains("crash"), "{msg}");
    }

    #[tokio::test]
    async fn operations_time_out_and_kill_blender() {
        let tmp = TempDir::new().unwrap();
        let server = fake_server(&tmp, &[("BLENDER_JOB_TIMEOUT_SECS", "1".to_string())]);
        make_project(&tmp, "p.blend");
        let started = std::time::Instant::now();
        let result = call(
            &server,
            "add_uv_map",
            json!({"project": "p", "object_name": "SLEEPME"}),
        )
        .await
        .unwrap();
        assert!(result.is_error);
        assert!(
            body(&result)["error"]
                .as_str()
                .unwrap()
                .contains("did not finish within 1s")
        );
        assert!(started.elapsed() < Duration::from_secs(15));
    }

    /// Unknown keys used to be dropped by the typed arguments, so a typo such
    /// as "colour" was accepted without any effect or hint.
    #[tokio::test]
    async fn unknown_settings_reach_the_script_and_are_reported() {
        let tmp = TempDir::new().unwrap();
        let server = fake_server(&tmp, &[]);
        make_project(&tmp, "p.blend");
        for (tool, args) in [
            (
                "apply_material",
                json!({"project": "p", "object_name": "C", "material": {"colour": [1, 0, 0]}}),
            ),
            (
                "setup_lighting",
                json!({"project": "p", "type": "sun", "settings": {"colour": [1, 0, 0]}}),
            ),
            (
                "add_primitive_objects",
                json!({"project": "p", "objects": [{"type": "cube", "colour": 1}]}),
            ),
        ] {
            let out = body_of(call(&server, tool, args).await);
            let notes = if tool == "setup_lighting" {
                &out["result"]
            } else {
                &out
            };
            assert_eq!(notes["ignored_settings"], json!(["colour"]), "{tool}");
        }
    }

    #[tokio::test]
    async fn edits_of_a_locked_project_give_up_with_a_reason() {
        let tmp = TempDir::new().unwrap();
        let server = fake_server(&tmp, &[("BLENDER_JOB_TIMEOUT_SECS", "1".to_string())]);
        make_project(&tmp, "SLEEPME.blend");
        let bake = body_of(call(&server, "bake_simulation", json!({"project": "SLEEPME"})).await);
        let id = bake["job_id"].as_str().unwrap().to_string();
        for _ in 0..40 {
            let status = body_of(call(&server, "get_job_status", json!({"job_id": id})).await);
            if status["status"] == "RUNNING" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let edit = call(
            &server,
            "add_uv_map",
            json!({"project": "SLEEPME", "object_name": "C"}),
        );
        let edit = tokio::time::timeout(Duration::from_secs(10), edit)
            .await
            .expect("an edit must not wait for the whole bake")
            .unwrap();
        assert!(edit.is_error);
        let msg = body(&edit)["error"].as_str().unwrap().to_string();
        assert!(msg.contains("locked"), "{msg}");
        body_of(call(&server, "cancel_job", json!({"job_id": id})).await);
    }

    #[tokio::test]
    async fn cancelling_a_job_that_waits_for_the_project_frees_its_slot() {
        let tmp = TempDir::new().unwrap();
        let server = fake_server(&tmp, &[("MAX_CONCURRENT_JOBS", "2".to_string())]);
        make_project(&tmp, "SLEEPME.blend");
        make_project(&tmp, "p.blend");
        let bake = json!({"project": "SLEEPME"});
        let first = body_of(call(&server, "bake_simulation", bake.clone()).await);
        tokio::time::sleep(Duration::from_millis(300)).await;
        let second = body_of(call(&server, "bake_simulation", bake).await);
        tokio::time::sleep(Duration::from_millis(300)).await;
        body_of(call(&server, "cancel_job", json!({"job_id": second["job_id"]})).await);
        let render = body_of(call(&server, "render_image", json!({"project": "p"})).await);
        let status = body_of(
            call(
                &server,
                "get_job_status",
                json!({"job_id": render["job_id"], "wait_seconds": 10}),
            )
            .await,
        );
        assert_eq!(status["status"], "COMPLETED", "{status}");
        body_of(call(&server, "cancel_job", json!({"job_id": first["job_id"]})).await);
    }

    #[tokio::test]
    async fn render_job_completes_with_output_path() {
        let tmp = TempDir::new().unwrap();
        let server = fake_server(&tmp, &[]);
        make_project(&tmp, "p.blend");
        let started = body_of(
            call(
                &server,
                "render_image",
                json!({"project": "p", "settings": {"format": "jpeg"}}),
            )
            .await,
        );
        let job_id = started["job_id"].as_str().unwrap().to_string();
        let expected = started["output_path"].as_str().unwrap().to_string();
        assert!(expected.ends_with(".jpg"));

        let status = body_of(
            call(
                &server,
                "get_job_status",
                json!({"job_id": job_id, "wait_seconds": 20}),
            )
            .await,
        );
        assert_eq!(status["status"], "COMPLETED", "{status}");
        let result = body_of(call(&server, "get_job_result", json!({"job_id": job_id})).await);
        assert_eq!(result["output_path"], expected);
        assert!(std::path::Path::new(&expected).is_file());
        let listed = body_of(call(&server, "list_jobs", json!({"status": "COMPLETED"})).await);
        assert_eq!(listed["count"], 1);
    }

    #[tokio::test]
    async fn running_job_reports_progress_and_cancel_kills_blender() {
        let tmp = TempDir::new().unwrap();
        let server = fake_server(&tmp, &[]);
        make_project(&tmp, "p.blend");
        let started = body_of(
            call(
                &server,
                "render_image",
                json!({"project": "p", "frame": 99}),
            )
            .await,
        );
        let job_id = started["job_id"].as_str().unwrap().to_string();

        // Wait for the status file to be picked up.
        let mut progressed = false;
        for _ in 0..40 {
            let status = body_of(call(&server, "get_job_status", json!({"job_id": job_id})).await);
            if status["status"] == "RUNNING" && status["progress"] == 42 {
                assert_eq!(status["message"], "half way");
                progressed = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        assert!(
            progressed,
            "progress from the status file was never reported"
        );

        let pid_file = tmp
            .path()
            .join("outputs/jobs")
            .join(format!("{job_id}.pid"));
        let pid = std::fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .to_string();

        let cancelled = body_of(call(&server, "cancel_job", json!({"job_id": job_id})).await);
        assert_eq!(cancelled["status"], "CANCELLED");

        let mut dead = false;
        for _ in 0..40 {
            let alive = std::process::Command::new("kill")
                .args(["-0", &pid])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !alive {
                dead = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        assert!(dead, "Blender process {pid} survived cancellation");
        let status = body_of(call(&server, "get_job_status", json!({"job_id": job_id})).await);
        assert_eq!(
            status["status"], "CANCELLED",
            "a killed job must stay cancelled"
        );
    }

    #[tokio::test]
    async fn queued_jobs_wait_for_a_slot_and_can_be_cancelled_while_queued() {
        let tmp = TempDir::new().unwrap();
        let server = fake_server(&tmp, &[("MAX_CONCURRENT_JOBS", "1".to_string())]);
        make_project(&tmp, "p.blend");
        let first = body_of(
            call(
                &server,
                "render_image",
                json!({"project": "p", "frame": 99}),
            )
            .await,
        );
        let second = body_of(call(&server, "render_image", json!({"project": "p"})).await);
        let second_id = second["job_id"].as_str().unwrap().to_string();
        tokio::time::sleep(Duration::from_millis(500)).await;
        let status = body_of(call(&server, "get_job_status", json!({"job_id": second_id})).await);
        assert_eq!(status["status"], "QUEUED");
        body_of(call(&server, "cancel_job", json!({"job_id": second_id})).await);
        body_of(call(&server, "cancel_job", json!({"job_id": first["job_id"]})).await);
        let status = body_of(call(&server, "get_job_status", json!({"job_id": second_id})).await);
        assert_eq!(status["status"], "CANCELLED");
    }
}

/// Every enum value offered in a schema must be handled by the script that
/// receives it (compared as quoted literals, ignoring case because the scripts
/// normalise some values with `upper()`).
#[test]
fn scripts_know_every_enum_value() {
    use crate::types::*;
    let scripts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts");
    let cases: &[(&str, &[&str])] = &[
        ("scene_builder.py", ProjectTemplate::ALL),
        ("scene_builder.py", PrimitiveType::ALL),
        ("scene_builder.py", LightingType::ALL),
        ("scene_builder.py", MaterialType::ALL),
        ("scene_builder.py", TextureType::ALL),
        ("scene_builder.py", ProjectionType::ALL),
        ("scene_builder.py", CompositorSetup::ALL),
        ("scene_builder.py", OptimizationType::ALL),
        ("scene_builder.py", ImportFormat::ALL),
        ("scene_builder.py", ExportFormat::ALL),
        ("render.py", VideoFormat::ALL),
        ("physics_sim.py", PhysicsType::ALL),
        ("modifiers.py", ModifierType::ALL),
        ("particles.py", SmokeType::ALL),
        ("particles.py", ParticleType::ALL),
        ("environment.py", EnvironmentType::ALL),
        ("geometry_nodes.py", GeometryNodeSetup::ALL),
        ("quick_effects.py", FurDensity::ALL),
        ("advanced_objects.py", AdvancedPrimitiveType::ALL),
    ];
    for (script, values) in cases {
        let source = std::fs::read_to_string(scripts.join(script))
            .unwrap()
            .to_ascii_lowercase();
        for value in *values {
            let literal = format!("\"{}\"", value.to_ascii_lowercase());
            assert!(source.contains(&literal), "{script} lacks {literal}");
        }
    }
}

/// Runs the scripts in a real Blender (4.2+). Not part of the default run:
///
/// ```text
/// BLENDER_PATH=/path/to/blender cargo test real_blender -- --ignored
/// ```
///
/// Uses Cycles only, so no OpenGL/EGL is needed.
mod real_blender {
    use super::*;
    use std::time::Duration;

    fn real_server(tmp: &TempDir) -> BlenderServer {
        let blender = std::env::var("BLENDER_PATH").expect("set BLENDER_PATH");
        server_with(tmp, &[("BLENDER_PATH", blender)])
    }

    async fn ok(server: &BlenderServer, tool: &str, args: Value) -> Value {
        body_of(call(server, tool, args).await)
    }

    async fn failure(server: &BlenderServer, tool: &str, args: Value) -> String {
        let result = call(server, tool, args).await.unwrap();
        assert!(result.is_error, "{tool} should have failed: {result:?}");
        body(&result)["error"].as_str().unwrap().to_string()
    }

    async fn job(server: &BlenderServer, tool: &str, args: Value) -> Value {
        let started = ok(server, tool, args).await;
        let id = &started["job_id"];
        let wait = json!({"job_id": id, "wait_seconds": 240});
        let status = ok(server, "get_job_status", wait).await;
        assert_eq!(status["status"], "COMPLETED", "{tool}: {status}");
        ok(server, "get_job_result", json!({"job_id": id})).await
    }

    async fn failed_job(server: &BlenderServer, tool: &str, args: Value) -> String {
        let started = ok(server, tool, args).await;
        let args = json!({"job_id": started["job_id"], "wait_seconds": 240});
        let status = ok(server, "get_job_status", args).await;
        assert_eq!(status["status"], "FAILED", "{tool}: {status}");
        status["error"].as_str().unwrap().to_string()
    }

    async fn scene(server: &BlenderServer, name: &str, objects: Value) {
        let settings = json!({"resolution": [32, 32], "frame_end": 4});
        let args = json!({"name": name, "template": "basic_scene", "settings": settings});
        ok(server, "create_blender_project", args).await;
        let args = json!({"project": name, "objects": objects});
        ok(server, "add_primitive_objects", args).await;
    }

    #[tokio::test]
    #[ignore = "needs BLENDER_PATH"]
    async fn fluid_bakes_cover_the_range_per_project_and_can_be_repeated() {
        let tmp = TempDir::new().unwrap();
        let server = real_server(&tmp);
        for project in ["one", "two"] {
            scene(&server, project, json!([{"type": "cube", "name": "C"}])).await;
            let args =
                json!({"project": project, "object_names": ["C", "Nope"], "domain_resolution": 16});
            let out = ok(&server, "quick_smoke", args).await;
            assert_eq!(out["result"]["skipped"], json!(["Nope"]));
        }
        for (project, start, end) in [("one", 1, 4), ("two", 1, 2), ("one", 1, 3), ("one", 2, 6)] {
            let args = json!({"project": project, "start_frame": start, "end_frame": end});
            job(&server, "bake_simulation", args).await;
            let bakes = fluid_bakes(&tmp, project);
            assert_eq!(bakes.len(), 1, "{project}: the old bake must go: {bakes:?}");
            assert_eq!(bakes[0].1, end - start + 1, "{project} {start}-{end}");
        }
    }

    /// `(directory, number of baked frames)` of every fluid bake of a project.
    fn fluid_bakes(tmp: &TempDir, project: &str) -> Vec<(std::path::PathBuf, usize)> {
        let entries = |dir: &std::path::Path| {
            std::fs::read_dir(dir)
                .map(|found| found.map(|e| e.unwrap().path()).collect::<Vec<_>>())
                .unwrap_or_default()
        };
        entries(&tmp.path().join("projects/fluid_cache").join(project))
            .iter()
            .flat_map(|domain| entries(domain))
            .filter(|dir| dir.join(".mcp_blender_bake").is_file())
            .map(|dir| (dir.clone(), entries(&dir.join("data")).len()))
            .collect()
    }

    /// Emitters without physics have nothing to bake and Blender never flags
    /// dynamic hair as baked; both used to fail the whole job. A fluid domain
    /// that cannot be baked must not cost the other bakes either.
    #[tokio::test]
    #[ignore = "needs BLENDER_PATH"]
    async fn what_can_be_baked_is_saved_and_the_rest_is_a_warning() {
        let tmp = TempDir::new().unwrap();
        let server = real_server(&tmp);
        let names = ["Cloth", "Still", "Hair", "Emitter", "Smoke"];
        let cubes: Vec<_> = names
            .iter()
            .map(|n| json!({"type": "cube", "name": n}))
            .collect();
        scene(&server, "b", json!(cubes)).await;
        let still = json!({"project": "b", "object_name": "Still", "particle_type": "emitter",
            "settings": {"count": 5, "physics_type": "NO"}});
        ok(&server, "add_particle_system", still).await;
        let bake = json!({"project": "b", "end_frame": 3});
        let error = failed_job(&server, "bake_simulation", bake.clone()).await;
        assert!(error.contains("Nothing to bake"), "{error}");

        let args = json!({"project": "b", "object_names": ["Smoke"], "domain_resolution": 16});
        ok(&server, "quick_smoke", args).await;
        // Nothing can be written below a file.
        let blocker = tmp.path().join("projects/fluid_cache");
        std::fs::write(&blocker, b"").unwrap();
        let error = failed_job(&server, "bake_simulation", bake.clone()).await;
        assert!(error.contains("Smoke Domain"), "{error}");

        let args = json!({"project": "b", "object_name": "Cloth", "physics_type": "cloth"});
        ok(&server, "setup_physics", args).await;
        let hair = json!({"project": "b", "object_name": "Hair", "particle_type": "hair",
            "settings": {"count": 5, "use_dynamics": true}});
        ok(&server, "add_particle_system", hair).await;
        let emitter = json!({"project": "b", "object_name": "Emitter", "particle_type": "emitter",
            "settings": {"count": 5}});
        ok(&server, "add_particle_system", emitter).await;
        let out = job(&server, "bake_simulation", bake.clone()).await;
        let point_caches = json!(["cloth", "hair", "particles"]);
        assert_eq!(out["result"]["baked"], point_caches, "{out}");
        let warning = out["result"]["warning"].as_str().unwrap();
        assert!(warning.contains("Smoke Domain"), "{warning}");

        std::fs::remove_file(&blocker).unwrap();
        let out = job(&server, "bake_simulation", bake).await;
        assert_eq!(
            out["result"]["baked"],
            json!(["cloth", "hair", "particles", "fluid:Smoke Domain"])
        );
        assert!(out["result"].get("warning").is_none(), "{out}");
        assert_eq!(fluid_bakes(&tmp, "b")[0].1, 3);
    }

    /// The saved project refers to the earlier bake until a new one is done.
    #[tokio::test]
    #[ignore = "needs BLENDER_PATH"]
    async fn cancelled_fluid_bake_keeps_the_earlier_one() {
        let tmp = TempDir::new().unwrap();
        let server = real_server(&tmp);
        scene(&server, "c", json!([{"type": "cube", "name": "C"}])).await;
        let args = json!({"project": "c", "object_names": ["C"], "domain_resolution": 16});
        ok(&server, "quick_smoke", args).await;
        let bake = |end: u32| json!({"project": "c", "end_frame": end});
        job(&server, "bake_simulation", bake(3)).await;
        let first = fluid_bakes(&tmp, "c");
        assert_eq!(first.len(), 1);
        // A directory that only looks like ours has no marker.
        let foreign = first[0].0.with_file_name("bake_by_hand");
        std::fs::create_dir(&foreign).unwrap();

        let started = ok(&server, "bake_simulation", bake(5000)).await;
        let mut partial = false;
        for _ in 0..600 {
            partial = fluid_bakes(&tmp, "c")
                .iter()
                .any(|b| b.0 != first[0].0 && b.1 > 0);
            if partial {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(partial, "the second bake never wrote a frame");
        let id = json!({"job_id": started["job_id"]});
        ok(&server, "cancel_job", id).await;
        assert!(fluid_bakes(&tmp, "c").contains(&first[0]));

        job(&server, "bake_simulation", bake(4)).await;
        let last = fluid_bakes(&tmp, "c");
        assert_eq!(last.len(), 1, "leftovers must go: {last:?}");
        assert_ne!(last[0].0, first[0].0);
        assert_eq!(last[0].1, 4);
        assert!(foreign.is_dir());
    }

    /// Names differing only in a space and an underscore used to share a file.
    #[tokio::test]
    #[ignore = "needs BLENDER_PATH"]
    async fn similar_names_do_not_share_files() {
        let tmp = TempDir::new().unwrap();
        let server = real_server(&tmp);
        let cubes = json!([{"type": "cube", "name": "A"}, {"type": "cube", "name": "B"}]);
        scene(&server, "s", cubes).await;
        for (object, name) in [("A", "Tank A"), ("B", "Tank_A")] {
            let args = json!({"project": "s", "object_name": object,
                "settings": {"domain_name": name, "resolution": 16}});
            ok(&server, "add_smoke_simulation", args).await;
        }
        let args = json!({"project": "s", "end_frame": 2});
        job(&server, "bake_simulation", args).await;
        let bakes = fluid_bakes(&tmp, "s");
        assert_eq!(bakes.len(), 2, "{bakes:?}");
        assert_ne!(bakes[0].0.parent(), bakes[1].0.parent());
    }

    #[tokio::test]
    #[ignore = "needs BLENDER_PATH"]
    async fn webm_and_batch_renders_write_their_files() {
        let tmp = TempDir::new().unwrap();
        let server = real_server(&tmp);
        scene(&server, "r", json!([{"type": "cube"}])).await;
        let camera = "../../../esc{a}#";
        let args = json!({"project": "r", "camera_name": camera});
        ok(&server, "setup_camera", args).await;
        let settings = json!({"engine": "CYCLES", "samples": 1, "denoise": false});
        let mut video = settings.clone();
        video["format"] = json!("WEBM");
        let args = json!({"project": "r", "end_frame": 2, "settings": video});
        let out = job(&server, "render_animation", args).await;
        assert!(std::path::Path::new(out["output_path"].as_str().unwrap()).is_file());

        // "Tank A" and "Tank_A" used to be written to the same file.
        let mut cameras = vec![camera, "Camera"];
        for name in ["Tank A", "Tank_A"] {
            let args = json!({"project": "r", "camera_name": name});
            ok(&server, "setup_camera", args).await;
            cameras.push(name);
        }
        let args = json!({"project": "r", "cameras": cameras, "settings": settings});
        job(&server, "batch_render", args).await;
        let batch = tmp.path().join("outputs/batch");
        let job_dir = std::fs::read_dir(&batch).unwrap().next().unwrap().unwrap();
        assert_eq!(std::fs::read_dir(job_dir.path()).unwrap().count(), 4);
    }

    #[tokio::test]
    #[ignore = "needs BLENDER_PATH"]
    async fn mistakes_are_reported_instead_of_ignored() {
        let tmp = TempDir::new().unwrap();
        let server = real_server(&tmp);
        let cubes = json!([{"type": "cube", "name": "A"}, {"type": "cube", "name": "B"}]);
        scene(&server, "m", cubes).await;

        let args =
            json!({"project": "m", "object_name": "A", "material": {"type": "metal", "colour": 1}});
        let out = ok(&server, "apply_material", args).await;
        assert_eq!(out["ignored_settings"], json!(["colour"]));

        let args = json!({"project": "m", "object_names": ["A", "Nope"], "target_name": "A"});
        assert!(
            failure(&server, "join_objects", args)
                .await
                .contains("Nope")
        );
        let args = json!({"project": "m", "object_name": "A", "constraint_type": "TRACK_TO", "target_object": "Nope"});
        assert!(
            failure(&server, "add_constraint", args)
                .await
                .contains("Nope")
        );
        let args = json!({"project": "m", "object_name": "A", "node_setup": "proximity_mask"});
        let error = failure(&server, "create_geometry_nodes", args).await;
        assert!(error.contains("target_object"), "{error}");
        let args = json!({"project": "m", "end_frame": 3});
        let bake = ok(&server, "bake_simulation", args).await;
        let args = json!({"job_id": bake["job_id"], "wait_seconds": 60});
        let status = ok(&server, "get_job_status", args).await;
        assert!(
            status["error"]
                .as_str()
                .unwrap()
                .contains("Nothing to bake")
        );

        // A and B have the same shape but not the same material.
        let args = json!({"project": "m", "optimization_type": "INSTANCE_OPTIMIZATION"});
        let out = ok(&server, "optimize_scene", args).await;
        assert_eq!(out["result"]["objects_instanced"], json!([]));

        let args = json!({"project": "m", "parent_name": "A", "children": ["B"]});
        ok(&server, "parent_objects", args).await;
        let args = json!({"project": "m", "parent_name": "B", "children": ["A"]});
        assert!(
            failure(&server, "parent_objects", args)
                .await
                .contains("loop")
        );
    }
}
