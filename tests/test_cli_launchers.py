"""Tests for the agent launchers in tools/cli.

The real CLIs are replaced by stubs that record their arguments, stdin and
environment, so nothing here needs a network, an API key or Docker.
"""

import json
import os
from pathlib import Path
import subprocess
import sys

import pytest

CLI = Path(__file__).parent.parent / "tools" / "cli"
OPENCODE = CLI / "agents" / "run_opencode.sh"
CRUSH = CLI / "agents" / "run_crush.sh"
KEY = "sk-or-test-key"
MODEL = "openrouter/particle-ai/particle-1"

pytestmark = pytest.mark.skipif(sys.platform == "win32", reason="POSIX shell launchers")

STUB = """#!{python}
import json, os, sys
if sys.argv[1:3] == ["image", "inspect"]:
    sys.exit(0)
with open({log!r}, "w") as f:
    json.dump({{"argv": [os.path.basename(sys.argv[0])] + sys.argv[1:],
               "stdin": sys.stdin.read(), "env": dict(os.environ)}}, f)
print("agent reply")
"""


@pytest.fixture(name="launch")
def fixture_launch(tmp_path):
    """Run a launcher with stubbed CLIs; returns (process, recorded call or None)."""
    bin_dir = tmp_path / "bin"
    work = tmp_path / "work"
    log = tmp_path / "call.json"
    bin_dir.mkdir()
    work.mkdir()
    for name in ("opencode", "crush", "docker", "claude"):
        stub = bin_dir / name
        stub.write_text(STUB.format(python=sys.executable, log=str(log)))
        stub.chmod(0o755)

    def run(script, *args, env=None, stdin=""):
        log.unlink(missing_ok=True)
        full_env = {"PATH": f"{bin_dir}:/usr/bin:/bin", "HOME": str(tmp_path), "OPENROUTER_API_KEY": KEY}
        full_env.update(env or {})
        proc = subprocess.run(
            ["bash", str(script), *args],
            cwd=work,
            env={k: v for k, v in full_env.items() if v is not None},
            input=stdin,
            capture_output=True,
            text=True,
            timeout=30,
            check=False,
        )
        return proc, json.loads(log.read_text()) if log.exists() else None

    run.work = work
    return run


@pytest.mark.parametrize("script", [OPENCODE, CRUSH])
def test_prompt_and_file_reach_the_agent_verbatim(launch, script):
    """Quotes, backslashes and shell syntax in a file must survive untouched."""
    nasty = "print('it''s')\n# $(touch pwned) `id` \\n {} \"x\"\n"
    (launch.work / "my code.py").write_text(nasty)
    args = ["-q", "fix 'this'", "-c", "my code.py"] if script == OPENCODE else ["-e", "my code.py"]
    for extra in ([], ["--container"]):
        proc, call = launch(script, *args, *extra)
        assert proc.returncode == 0, proc.stderr
        assert nasty in call["stdin"]
        assert not (launch.work / "pwned").exists()
        assert proc.stdout == "agent reply\n", "status messages must not mix with the reply"


@pytest.mark.parametrize("script", [OPENCODE, CRUSH])
def test_key_is_never_printed_or_put_on_a_command_line(launch, script):
    """The key is forwarded by name only."""
    proc, call = launch(script, "-q", "hi", "--container")
    assert call["argv"][0] == "docker"
    assert KEY not in " ".join(call["argv"])
    assert KEY[-4:] not in proc.stdout + proc.stderr
    assert call["env"]["OPENROUTER_API_KEY"] == KEY


@pytest.mark.parametrize("script", [OPENCODE, CRUSH])
def test_single_query_pins_the_model(launch, script):
    """The documented default model is what the CLI is told to use."""
    _, call = launch(script, "-q", "hi")
    assert call["argv"][call["argv"].index("-m") + 1] == MODEL


@pytest.mark.parametrize("script,variable", [(OPENCODE, "OPENCODE_MODEL"), (CRUSH, "CRUSH_MODEL")])
def test_model_prefix_is_not_doubled(launch, script, variable):
    """The id is accepted with and without the openrouter/ prefix."""
    for value in ("vendor/other", "openrouter/vendor/other"):
        _, call = launch(script, "-q", "hi", env={variable: value})
        assert call["argv"][call["argv"].index("-m") + 1] == "openrouter/vendor/other"


def test_interactive_opencode_uses_the_configured_model(launch):
    """OPENCODE_MODEL is not an OpenCode variable, so it must go through config."""
    _, call = launch(OPENCODE, env={"OPENCODE_MODEL": "vendor/other"})
    assert call["argv"] == ["opencode", "--standalone"]
    assert json.loads(call["env"]["OPENCODE_CONFIG_CONTENT"])["model"] == "openrouter/vendor/other"


def test_opencode_plan_selects_the_plan_agent(launch):
    """--plan used to be accepted and ignored."""
    _, call = launch(OPENCODE, "-q", "hi", "-p")
    assert call["argv"][-2:] == ["--agent", "plan"]


def test_env_file_exports_only_the_named_variable(launch):
    """Other secrets in .env must not reach the agent."""
    (launch.work / ".env").write_text("GITHUB_TOKEN=ghp_other\nexport OPENROUTER_API_KEY='from-file' # note\n")
    _, call = launch(OPENCODE, "-q", "hi", env={"OPENROUTER_API_KEY": None})
    assert call["env"]["OPENROUTER_API_KEY"] == "from-file"
    assert "GITHUB_TOKEN" not in call["env"]


@pytest.mark.parametrize(
    "script,args",
    [
        (OPENCODE, ["-q"]),
        (OPENCODE, ["-q", "x", "-c", "missing.py"]),
        (OPENCODE, ["-p"]),
        (OPENCODE, ["-q", ""]),
        (CLI / "containers" / "run_opencode_simple.sh", ["-q", ""]),
        (CRUSH, ["-q", ""]),
        (CRUSH, ["-s", "detailed"]),
        (CRUSH, ["-t", "rust"]),
        (CRUSH, ["-q", "x", "-t", "rust"]),
        (CRUSH, ["-e", "missing.py"]),
        (CRUSH, ["-q", "x", "-s", "nope"]),
        (CRUSH, ["--bogus"]),
    ],
)
def test_bad_usage_fails_before_calling_the_agent(launch, script, args):
    """Mistakes are errors, not silently different requests."""
    proc, call = launch(script, *args)
    assert proc.returncode == 1
    assert "[ERROR]" in proc.stderr
    assert call is None


@pytest.mark.parametrize("name,cli", [("run_opencode_container.sh", "opencode"), ("run_crush_container.sh", "crush")])
def test_container_wrappers_use_the_agents_service(launch, name, cli):
    """The wrappers run the same CLI through docker compose."""
    _, call = launch(CLI / "containers" / name, "-q", "hi")
    argv = call["argv"]
    assert argv[:2] == ["docker", "compose"]
    assert argv[argv.index("openrouter-agents") + 1] == cli


def test_run_claude_forwards_arguments(launch):
    """Arguments used to be dropped."""
    _, call = launch(CLI / "agents" / "run_claude.sh", "--print", "two words")
    assert call["argv"] == ["claude", "--print", "two words"]
    _, call = launch(CLI / "agents" / "run_claude.sh")
    assert call["argv"] == ["claude"], "without a terminal, permission prompts stay on"


@pytest.mark.parametrize("path", ["agents/run_codex.sh", "agents/run_gemini.sh", "containers/run_codex_container.sh"])
def test_legacy_agents_are_refused(launch, path):
    """Codex and Gemini are not allowed in this lab."""
    proc, call = launch(CLI / path, env={"ALLOW_LEGACY_AGENTS": os.environ.get("UNSET_FOR_TEST", "")})
    assert proc.returncode == 1
    assert call is None
