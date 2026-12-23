"""Tests for playpen runner types and DockerRunner."""

from __future__ import annotations

import json
import tempfile
from pathlib import Path

import pytest

from retort.playpen.runner import PlaypenRunner, RunArtifacts, StackConfig, TaskSpec
from retort.playpen.docker_runner import DockerRunner


def _fake_guard(stdout="", stderr="", returncode=0, elapsed=60.0, kill_reason=None):
    """Stand-in for ``_run_with_progress_guard`` in ``LocalRunner.execute`` tests.

    ``execute()`` drives the agent through ``_run_with_progress_guard`` (Popen +
    stall guard), NOT ``subprocess.run`` — so these tests patch the guard directly
    rather than a subprocess call it never makes. The real guard streams the
    agent's stdout/stderr into the workspace log files, so this mirror writes them
    too (one test asserts on them) and returns the guard's
    ``(returncode, stdout, stderr, elapsed, kill_reason)`` tuple. ``elapsed``
    defaults to 60s so the local-inference cost math is exercised.
    """
    def _run(cmd, cwd, env, hard_wall_secs, stall_secs, poll_secs=15, **_ignored):
        Path(cwd).joinpath("_agent_stdout.log").write_text(stdout)
        Path(cwd).joinpath("_agent_stderr.log").write_text(stderr)
        return (returncode, stdout, stderr, elapsed, kill_reason)

    return _run


@pytest.fixture(autouse=True)
def _no_real_venv(request, monkeypatch):
    """Stub the per-workspace venv build unless a test opts in.

    provision() creates a real venv for every python stack -- ~2.2 s each.
    Only two tests in this file assert on that venv; the other fifteen check
    metadata, cost and stack.json and were paying ~33 s of the suite for a
    venv they never read. Opt back in with @pytest.mark.real_venv.
    """
    if request.node.get_closest_marker("real_venv"):
        return
    from retort.playpen import local_runner
    monkeypatch.setattr(local_runner, "ensure_python_venv", lambda workspace: None)

class TestStackConfig:
    def test_from_run_config_basic(self):
        config = {"language": "python", "agent": "claude-code", "framework": "fastapi"}
        stack = StackConfig.from_run_config(config)
        assert stack.language == "python"
        assert stack.agent == "claude-code"
        assert stack.framework == "fastapi"
        assert stack.extra == {}

    def test_from_run_config_with_extras(self):
        config = {
            "language": "go",
            "agent": "cursor",
            "framework": "stdlib",
            "app_type": "cli-tool",
        }
        stack = StackConfig.from_run_config(config)
        assert stack.language == "go"
        assert stack.extra == {"app_type": "cli-tool"}

    def test_from_run_config_missing_fields(self):
        config = {"language": "rust"}
        stack = StackConfig.from_run_config(config)
        assert stack.language == "rust"
        assert stack.agent == "unknown"
        assert stack.framework == "unknown"


class TestRunArtifacts:
    def test_succeeded_true(self):
        a = RunArtifacts(exit_code=0)
        assert a.succeeded is True

    def test_succeeded_false(self):
        a = RunArtifacts(exit_code=1)
        assert a.succeeded is False

    def test_to_dict(self):
        a = RunArtifacts(exit_code=0, duration_seconds=5.0, token_count=1000)
        d = a.to_dict()
        assert d["exit_code"] == 0
        assert d["duration_seconds"] == 5.0
        assert d["token_count"] == 1000
        assert d["succeeded"] is True

    def test_to_json(self):
        a = RunArtifacts(exit_code=0)
        j = a.to_json()
        assert '"exit_code": 0' in j


class TestDockerRunner:
    def test_implements_protocol(self):
        runner = DockerRunner()
        assert isinstance(runner, PlaypenRunner)

    def test_provision_creates_workspace(self):
        with tempfile.TemporaryDirectory() as tmpdir:
            runner = DockerRunner(work_dir=Path(tmpdir))
            stack = StackConfig(language="python", agent="test", framework="fastapi")
            task = TaskSpec(name="test-task", description="Test", prompt="Do something")

            env_id = runner.provision(stack, task)
            assert env_id.startswith("retort-")

            # Check workspace was created
            env_dir = Path(tmpdir) / env_id
            assert env_dir.exists()
            assert (env_dir / "TASK.md").exists()
            assert (env_dir / "stack.json").exists()

            runner.teardown(env_id)
            assert not env_dir.exists()

    def test_no_docker_fails_closed(self, monkeypatch):
        """Without `docker` the runner must FAIL the cell, never simulate one:
        a simulated result (random tokens, random pass/fail) is
        indistinguishable from a real one in the scores."""
        monkeypatch.setattr("retort.playpen.docker_runner.shutil.which",
                            lambda name: None)
        with tempfile.TemporaryDirectory() as tmpdir:
            runner = DockerRunner(work_dir=Path(tmpdir))
            stack = StackConfig(language="python", agent="test", framework="fastapi")
            task = TaskSpec(name="test-task", description="Test", prompt="Do something")

            env_id = runner.provision(stack, task)
            artifacts = runner.execute(env_id, stack, task)

            assert not artifacts.succeeded
            assert "docker is not on PATH" in artifacts.stderr
            assert artifacts.token_count == 0
            assert "simulated" not in artifacts.stdout
            assert not hasattr(runner, "_simulate_run")

            runner.teardown(env_id)


class TestLocalRunnerSupportFiles:
    def test_provision_copies_support_files(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        # A fake support repo (e.g. brazil-bench/benchmark-template).
        support = tmp_path / "support"
        support.mkdir()
        (support / "README.md").write_text("# brazil-bench\n")
        (support / "data").mkdir()
        (support / "data" / "matches.csv").write_text("id,team\n1,SP\n")
        (support / ".git").mkdir()
        (support / ".git" / "config").write_text("[core]\n")  # source git → skipped

        work = tmp_path / "work"
        runner = LocalRunner(work_dir=work)
        stack = StackConfig(language="python", agent="claude-code", framework="fastapi")
        task = TaskSpec(
            name="test-with-support",
            description="task with support files",
            prompt="Do the thing using data/matches.csv",
            support_dir=support,
        )

        env_id = runner.provision(stack, task)
        env_dir = work / env_id

        # Support files copied
        assert (env_dir / "README.md").exists()
        assert (env_dir / "data" / "matches.csv").exists()
        assert (env_dir / "data" / "matches.csv").read_text().startswith("id,team")

        # Source .git NOT copied — the env's .git is from a fresh `git
        # init`, which never has the source's `[core]` line in its config.
        env_git_config = (env_dir / ".git" / "config").read_text()
        assert "[core]\n" not in env_git_config or "filemode" in env_git_config

        # TASK.md and stack.json still written (and TASK.md = the task prompt,
        # not anything the support repo might have had)
        assert (env_dir / "TASK.md").read_text() == task.prompt
        assert (env_dir / "stack.json").exists()

        # A new git repo was initialized
        assert (env_dir / ".git").exists()

        runner.teardown(env_id)

    def test_provision_no_support_unchanged(self, tmp_path):
        """Tasks without support_dir behave exactly as before."""
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(work_dir=tmp_path)
        stack = StackConfig(language="go", agent="claude-code", framework="stdlib")
        task = TaskSpec(name="plain", description="d", prompt="hi")
        env_id = runner.provision(stack, task)
        env_dir = tmp_path / env_id

        assert (env_dir / "TASK.md").exists()
        assert (env_dir / "stack.json").exists()
        # Only the files we wrote + .git from init
        names = {p.name for p in env_dir.iterdir()}
        assert names == {"TASK.md", "stack.json", ".git"}

        runner.teardown(env_id)


class TestLocalRunnerModelVersioning:
    """Versioned model IDs pass through to the --model flag unchanged."""

    def _cmd(self, model: str) -> list[str]:
        from retort.playpen.local_runner import LocalRunner
        runner = LocalRunner()
        stack = StackConfig(
            language="python",
            agent="claude-code",
            framework="fastapi",
            extra={"model": model},
        )
        task = TaskSpec(name="t", description="d", prompt="p")
        return runner._build_agent_command(stack, task)

    def test_alias_opus_resolves_to_versioned_id(self):
        from retort.playpen.local_runner import MODEL_ALIASES
        cmd = self._cmd("opus")
        assert "--model" in cmd
        idx = cmd.index("--model")
        assert cmd[idx + 1] == MODEL_ALIASES["opus"]

    def test_alias_sonnet_resolves_to_versioned_id(self):
        from retort.playpen.local_runner import MODEL_ALIASES
        cmd = self._cmd("sonnet")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == MODEL_ALIASES["sonnet"]

    def test_versioned_opus_46_passes_through(self):
        cmd = self._cmd("claude-opus-4-6")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == "claude-opus-4-6"

    def test_versioned_opus_47_passes_through(self):
        cmd = self._cmd("claude-opus-4-7")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == "claude-opus-4-7"

    def test_versioned_opus_48_passes_through(self):
        cmd = self._cmd("claude-opus-4-8")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == "claude-opus-4-8"
        assert "--settings" not in cmd  # non-fast: no fastMode setting

    def test_fast_model_strips_suffix_and_enables_fast_mode(self):
        cmd = self._cmd("claude-opus-4-8-fast")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == "claude-opus-4-8"  # suffix stripped to base model
        assert "--settings" in cmd
        assert cmd[cmd.index("--settings") + 1] == '{"fastMode": true}'

    def test_fast_alias_resolves_and_enables_fast_mode(self):
        cmd = self._cmd("opus-4.8-fast")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == "claude-opus-4-8"
        assert '{"fastMode": true}' in cmd

    def test_no_model_flag_when_absent(self):
        from retort.playpen.local_runner import LocalRunner
        runner = LocalRunner()
        stack = StackConfig(language="python", agent="claude-code", framework="fastapi")
        task = TaskSpec(name="t", description="d", prompt="p")
        cmd = runner._build_agent_command(stack, task)
        assert "--model" not in cmd

    def test_stack_json_includes_extra_factors(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner
        runner = LocalRunner(work_dir=tmp_path)
        stack = StackConfig(
            language="python",
            agent="claude-code",
            framework="fastapi",
            extra={"model": "claude-opus-4-7", "tooling": "none"},
        )
        task = TaskSpec(name="t", description="d", prompt="hi")
        env_id = runner.provision(stack, task)
        env_dir = tmp_path / env_id
        data = json.loads((env_dir / "stack.json").read_text())
        assert data["language"] == "python"
        assert data["model"] == "claude-opus-4-7"
        assert data["tooling"] == "none"
        runner.teardown(env_id)

    def test_stack_json_records_model_from_local_agent_profile(self, tmp_path):
        """A local run identifies its model via the agent profile, not a model=
        factor. stack.json must still record it, so master.db never ingests a
        blank model (the bug that forced slug-based model guessing downstream)."""
        from retort.config.schema import LocalAgentConfig
        from retort.playpen.local_runner import LocalRunner
        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={
                "hermes-local": LocalAgentConfig(
                    harness="omp", model="mlxlocal/Qwen3.6-35B-A3B"
                )
            },
        )
        stack = StackConfig(
            language="python", agent="hermes-local", framework="none",
            extra={"prompt": "neutral"},  # note: no model= factor
        )
        task = TaskSpec(name="t", description="d", prompt="hi")
        env_id = runner.provision(stack, task)
        data = json.loads((tmp_path / env_id / "stack.json").read_text())
        assert data["model"] == "mlxlocal/Qwen3.6-35B-A3B"
        runner.teardown(env_id)

    def test_eval_model_triggers_post_run_evaluate(self, tmp_path):
        """When eval_model is set, _post_run_evaluate is called on success."""
        from unittest.mock import patch, MagicMock
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(work_dir=tmp_path, eval_model="haiku")
        with patch.object(runner, "_post_run_evaluate") as mock_eval:
            stack = StackConfig(language="python", agent="claude-code", framework="fastapi")
            task = TaskSpec(name="t", description="d", prompt="hi")
            env_id = runner.provision(stack, task)
            # Simulate a successful agent run via patched subprocess
            fake_result = MagicMock()
            fake_result.returncode = 0
            fake_result.stdout = ""
            fake_result.stderr = ""
            with patch("retort.playpen.local_runner._run_with_progress_guard",
                       _fake_guard(fake_result.stdout, fake_result.stderr, fake_result.returncode)):
                runner.execute(env_id, stack, task)
            mock_eval.assert_called_once()

    def test_find_skill_path_locates_skill(self, tmp_path):
        from retort.playpen.local_runner import _find_skill_path
        skills_dir = tmp_path / "skills" / "evaluate-run"
        skills_dir.mkdir(parents=True)
        skill_file = skills_dir / "SKILL.md"
        skill_file.write_text("# skill")
        run_dir = tmp_path / "experiment" / "runs" / "rep1"
        run_dir.mkdir(parents=True)
        assert _find_skill_path("evaluate-run", start=run_dir) == skill_file

    def test_find_skill_path_returns_none_when_missing(self, tmp_path):
        from retort.playpen.local_runner import _find_skill_path
        assert _find_skill_path("evaluate-run", start=tmp_path) is None

    def test_versioned_alias_opus_46_resolves(self):
        cmd = self._cmd("opus-4.6")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == "claude-opus-4-6"

    def test_versioned_alias_opus_47_resolves(self):
        cmd = self._cmd("opus-4.7")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == "claude-opus-4-7"

    def test_versioned_alias_sonnet_45_resolves(self):
        cmd = self._cmd("sonnet-4.5")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == "claude-sonnet-4-5"

    def test_versioned_alias_sonnet_46_resolves(self):
        cmd = self._cmd("sonnet-4.6")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == "claude-sonnet-4-6"

    def test_versioned_alias_haiku_45_resolves(self):
        cmd = self._cmd("haiku-4.5")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == "claude-haiku-4-5"

    def test_unknown_string_passes_through(self):
        cmd = self._cmd("my-custom-model")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == "my-custom-model"

    def test_short_alias_opus_still_resolves(self):
        from retort.playpen.local_runner import MODEL_ALIASES
        cmd = self._cmd("opus")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == MODEL_ALIASES["opus"]

    def test_short_alias_haiku_still_resolves(self):
        from retort.playpen.local_runner import MODEL_ALIASES
        cmd = self._cmd("haiku")
        idx = cmd.index("--model")
        assert cmd[idx + 1] == MODEL_ALIASES["haiku"]


class TestLocalRunnerOmpHarness:
    def _profile(self, **kwargs):
        from retort.config.schema import LocalAgentConfig

        return LocalAgentConfig(harness="omp", **kwargs)

    def test_builds_omp_command_with_model_factor(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"qwen-local": self._profile()},
        )
        stack = StackConfig(
            language="python",
            agent="qwen-local",
            framework="stdlib",
            extra={"model": "moe"},
        )
        task = TaskSpec(name="plain", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task)

        assert cmd[:5] == ["omp", "-p", "--no-session", "--mode", "json"]
        assert "--model" in cmd
        assert cmd[cmd.index("--model") + 1] == "moe"
        assert "You are working in python." in cmd[-1]
        assert "Read TASK.md" in cmd[-1]

    def test_builds_arbitrary_agent_name_with_omp_harness(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"pi-dense": self._profile(model="dense")},
        )
        stack = StackConfig(language="go", agent="pi-dense", framework="stdlib")
        task = TaskSpec(name="plain", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task)

        assert cmd[0] == "omp"
        assert cmd[cmd.index("--model") + 1] == "dense"
        assert "You are working in go." in cmd[-1]

    def test_design_model_overrides_profile_and_default_model(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            default_model="global",
            local_agents={"qwen-local": self._profile(model="dense")},
        )
        stack = StackConfig(
            language="python",
            agent="qwen-local",
            framework="stdlib",
            extra={"model": "moe"},
        )
        task = TaskSpec(name="plain", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task)

        assert "--model" in cmd
        assert cmd[cmd.index("--model") + 1] == "moe"
        assert "dense" not in cmd
        assert "global" not in cmd

    def test_builds_omp_command_with_profile_thinking(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"qwen-local": self._profile(thinking="minimal")},
        )
        stack = StackConfig(language="python", agent="qwen-local", framework="stdlib")
        task = TaskSpec(name="plain", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task)

        assert "--thinking" in cmd
        assert cmd[cmd.index("--thinking") + 1] == "minimal"


class TestLocalRunnerGeminiHarness:
    def _profile(self, **kwargs):
        from retort.config.schema import LocalAgentConfig

        return LocalAgentConfig(harness="gemini", **kwargs)

    def test_builds_gemini_command_with_model_factor(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"gemini": self._profile()},
        )
        stack = StackConfig(
            language="go",
            agent="gemini",
            framework="stdlib",
            extra={"model": "gemini-2.5-pro"},
        )
        task = TaskSpec(name="plain", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task)

        assert cmd[:5] == ["gemini", "--yolo", "--skip-trust", "--output-format", "json"]
        assert cmd[cmd.index("--model") + 1] == "gemini-2.5-pro"
        # The prompt is the value after --prompt, and carries the language steer.
        assert "You are working in go." in cmd[cmd.index("--prompt") + 1]
        assert "Read TASK.md" in cmd[cmd.index("--prompt") + 1]

    def test_gemini_profile_model_default_applies(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"gemini": self._profile(model="gemini-2.5-flash")},
        )
        stack = StackConfig(language="rust", agent="gemini", framework="stdlib")
        task = TaskSpec(name="plain", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task)

        assert cmd[cmd.index("--model") + 1] == "gemini-2.5-flash"

    def test_parse_gemini_usage_real_cli_shape(self):
        # The ACTUAL `gemini --output-format json` output (CLI 0.46, captured
        # from a live run): one {response, stats} object where stats.models is
        # keyed BY model name and token fields are the CLI's own names
        # (input/candidates/cached/total/thoughts) — NOT the API *TokenCount
        # names. `thoughts` (thinking tokens) bill as output.
        import json

        from retort.playpen.local_runner import (
            GEMINI_PRICING, _parse_agent_usage, _parse_gemini_usage,
        )

        out = json.dumps({
            "session_id": "abc",
            "response": "ok",
            "stats": {"models": {"gemini-2.5-flash": {
                "api": {"totalRequests": 2, "totalLatencyMs": 14038},
                "tokens": {"input": 7798, "prompt": 7798, "candidates": 1,
                           "total": 7839, "cached": 0, "thoughts": 40, "tool": 0},
            }}},
        })
        tokens, meta = _parse_gemini_usage(out)
        assert tokens == 7839                       # reported total
        assert meta["input_tokens"] == "7798"
        assert meta["output_tokens"] == "41"        # candidates(1) + thoughts(40)
        assert meta["thoughts_tokens"] == "40"
        assert meta["model"] == "gemini-2.5-flash"  # from the stats.models key
        in_rate, out_rate = GEMINI_PRICING["gemini-2.5-flash"]
        expected = (7798 * in_rate + 41 * out_rate) / 1_000_000
        assert abs(float(meta["total_cost_usd"]) - expected) < 1e-9
        assert _parse_agent_usage("gemini", out) == (tokens, meta)  # dispatch routes here

    def test_parse_gemini_usage_unknown_model_zero_cost(self):
        import json

        from retort.playpen.local_runner import _parse_gemini_usage

        out = json.dumps({"stats": {"models": {"gemini-9-ultra": {"tokens": {
            "input": 100, "candidates": 50, "total": 150,
        }}}}})
        tokens, meta = _parse_gemini_usage(out)
        assert tokens == 150
        assert meta["total_cost_usd"] == "0.0"  # unknown model -> no derived cost

    def test_parse_gemini_usage_api_name_fallback(self):
        # Robustness: if a future schema drops the stats.models nesting and uses
        # API field names, the recursive fallback still extracts tokens.
        import json

        from retort.playpen.local_runner import _parse_gemini_usage

        out = json.dumps({"usage": {
            "promptTokenCount": 1000, "candidatesTokenCount": 200, "totalTokenCount": 1200,
        }})
        tokens, meta = _parse_gemini_usage(out)
        assert tokens == 1200
        assert meta["input_tokens"] == "1000"
        assert meta["output_tokens"] == "200"

    def test_parse_gemini_usage_bad_json_safe(self):
        from retort.playpen.local_runner import _parse_gemini_usage

        assert _parse_gemini_usage("not json") == (0, {})


    def test_design_thinking_off_omits_omp_flag(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"qwen-local": self._profile(thinking="minimal")},
        )
        stack = StackConfig(
            language="python",
            agent="qwen-local",
            framework="stdlib",
            extra={"thinking": "off"},
        )
        task = TaskSpec(name="plain", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task)

        assert "--thinking" not in cmd

    def test_parse_omp_usage_from_json_events(self):
        from retort.playpen.local_runner import _parse_agent_usage

        stdout = (
            '{"type":"session","id":"s1"}\n'
            '{"type":"message_end","message":{"provider":"llama.cpp",'
            '"model":"gemma.gguf","usage":{"input":20,"output":5,'
            '"cacheRead":3,"cacheWrite":2,"totalTokens":30,'
            '"cost":{"total":0.0123}},"stopReason":"stop"}}\n'
        )

        token_count, metadata = _parse_agent_usage("omp", stdout)

        assert token_count == 30
        assert metadata["input_tokens"] == "20"
        assert metadata["output_tokens"] == "5"
        assert metadata["cache_read_input_tokens"] == "3"
        assert metadata["cache_creation_input_tokens"] == "2"
        assert metadata["total_cost_usd"] == "0.0123"
        assert metadata["provider"] == "llama.cpp"
        assert metadata["model"] == "gemma.gguf"
        assert metadata["stop_reason"] == "stop"

    def test_execute_omp_plain_output_succeeds_without_usage(self, tmp_path):
        from unittest.mock import MagicMock, patch

        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"qwen-local": self._profile()},
        )
        stack = StackConfig(language="python", agent="qwen-local", framework="stdlib")
        task = TaskSpec(name="plain", description="d", prompt="hi")
        env_id = runner.provision(stack, task)

        fake_result = MagicMock()
        fake_result.returncode = 0
        fake_result.stdout = "completed\n"
        fake_result.stderr = ""
        with patch("retort.playpen.local_runner._run_with_progress_guard",
                   _fake_guard(fake_result.stdout, fake_result.stderr, fake_result.returncode)):
            artifacts = runner.execute(env_id, stack, task)

        assert artifacts.succeeded is True
        assert artifacts.stdout == "completed\n"
        assert artifacts.token_count == 0

    def test_execute_persists_full_agent_output_for_diagnosis(self, tmp_path):
        # The full stdout/stderr is the only record of WHY a run failed; the runner
        # writes it into the run dir (the archive) so failures are diagnosable.
        from unittest.mock import MagicMock, patch

        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"qwen-local": self._profile()},
        )
        stack = StackConfig(language="python", agent="qwen-local", framework="stdlib")
        task = TaskSpec(name="plain", description="d", prompt="hi")
        env_id = runner.provision(stack, task)
        ws = runner._envs[env_id].workspace

        fake_result = MagicMock()
        fake_result.returncode = 1
        fake_result.stdout = '{"type":"step_finish"}\nlong full stream'
        fake_result.stderr = "permission requested: external_directory; auto-rejecting"
        with patch("retort.playpen.local_runner._run_with_progress_guard",
                   _fake_guard(fake_result.stdout, fake_result.stderr, fake_result.returncode)):
            runner.execute(env_id, stack, task)

        assert (ws / "_agent_stdout.log").read_text() == fake_result.stdout
        assert "external_directory" in (ws / "_agent_stderr.log").read_text()

    def test_unknown_agent_still_captures_claude_cost(self, tmp_path):
        """Regression for the PR#6 (OMP harness) cost-drop bug.

        A design that leaves the agent factor unset records agent="unknown".
        The command builder runs it as claude-code, so claude emits a cost JSON
        — but before the fix the usage parser was handed the raw "unknown"
        harness name and silently returned empty metadata, so _cost_usd/_tokens
        were dropped (only runner-measured _duration_seconds survived). This is
        exactly what wiped cost from experiments 7 and 8.
        """
        from unittest.mock import MagicMock, patch

        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(work_dir=tmp_path)
        stack = StackConfig(language="erlang", agent="unknown", framework="unknown")
        task = TaskSpec(name="plain", description="d", prompt="hi")
        env_id = runner.provision(stack, task)

        fake_result = MagicMock()
        fake_result.returncode = 0
        fake_result.stdout = (
            '{"total_cost_usd": 0.42, "num_turns": 7, '
            '"usage": {"input_tokens": 100, "output_tokens": 50}}'
        )
        fake_result.stderr = ""
        with patch("retort.playpen.local_runner._run_with_progress_guard",
                   _fake_guard(fake_result.stdout, fake_result.stderr, fake_result.returncode)):
            artifacts = runner.execute(env_id, stack, task)

        assert artifacts.succeeded is True
        assert artifacts.metadata.get("total_cost_usd") == "0.42"
        assert artifacts.metadata.get("num_turns") == "7"
        assert artifacts.token_count == 150

    def test_fast_mode_doubles_reported_cost(self, tmp_path):
        """Fast mode bills at 2× but the CLI reports the standard-rate cost.

        Verified by probe: a fastMode call returns the standard-priced
        total_cost_usd, not 2×. The runner scales fast-mode runs up so the
        recorded cost matches what's actually charged (Opus-4.8 fast = $10/$50
        per Mtok vs $5/$25 standard).
        """
        from unittest.mock import MagicMock, patch

        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(work_dir=tmp_path)
        stack = StackConfig(language="go", agent="unknown", framework="unknown",
                            extra={"model": "claude-opus-4-8-fast"})
        task = TaskSpec(name="plain", description="d", prompt="hi")
        env_id = runner.provision(stack, task)

        fake_result = MagicMock()
        fake_result.returncode = 0
        fake_result.stdout = '{"total_cost_usd": 0.50, "usage": {"output_tokens": 10}}'
        fake_result.stderr = ""
        with patch("retort.playpen.local_runner._run_with_progress_guard",
                   _fake_guard(fake_result.stdout, fake_result.stderr, fake_result.returncode)):
            artifacts = runner.execute(env_id, stack, task)

        # 0.50 standard-rate -> 1.00 at the 2× fast premium.
        assert artifacts.metadata.get("total_cost_usd") == "1.0"
        assert artifacts.metadata.get("fast_mode_cost_multiplier") == "2.0"

    def test_non_fast_model_cost_unchanged(self, tmp_path):
        from unittest.mock import MagicMock, patch

        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(work_dir=tmp_path)
        stack = StackConfig(language="go", agent="unknown", framework="unknown",
                            extra={"model": "claude-opus-4-8"})
        task = TaskSpec(name="plain", description="d", prompt="hi")
        env_id = runner.provision(stack, task)

        fake_result = MagicMock()
        fake_result.returncode = 0
        fake_result.stdout = '{"total_cost_usd": 0.50, "usage": {"output_tokens": 10}}'
        fake_result.stderr = ""
        with patch("retort.playpen.local_runner._run_with_progress_guard",
                   _fake_guard(fake_result.stdout, fake_result.stderr, fake_result.returncode)):
            artifacts = runner.execute(env_id, stack, task)

        assert artifacts.metadata.get("total_cost_usd") == "0.5"
        assert "fast_mode_cost_multiplier" not in artifacts.metadata

    def test_omp_prompt_factor_injected(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        prompts_dir = tmp_path / "prompts"
        prompts_dir.mkdir()
        (prompts_dir / "verbose.md").write_text("Be very explicit in your comments.")

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"qwen-local": self._profile()},
            prompts_dir=prompts_dir,
        )
        stack = StackConfig(
            language="python",
            agent="qwen-local",
            framework="stdlib",
            extra={"prompt": "verbose"},
        )
        task = TaskSpec(name="plain", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task)

        assert "Be very explicit in your comments." in cmd[-1]

    def test_omp_prompt_none_not_injected(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"qwen-local": self._profile()},
        )
        stack = StackConfig(
            language="python",
            agent="qwen-local",
            framework="stdlib",
            extra={"prompt": "none"},
        )
        task = TaskSpec(name="plain", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task)

        # Prompt text is the last arg; it should contain no injected content
        assert "none" not in cmd[-1]

    def test_parse_omp_usage_sums_across_turns(self):
        from retort.playpen.local_runner import _parse_agent_usage

        # omp emits one message_end per turn carrying THAT turn's usage; per-run
        # cost/tokens are the sum across turns, not the final turn (the old
        # last-wins behaviour under-counted multi-turn runs ~14x / -93%).
        stdout = (
            '{"type":"message_end","message":{"provider":"llama.cpp",'
            '"model":"first.gguf","usage":{"input":10,"output":2,'
            '"totalTokens":12,"cost":{"total":0.001}},"stopReason":"stop"}}\n'
            '{"type":"message_end","message":{"provider":"mlx",'
            '"model":"final.gguf","usage":{"input":20,"output":5,'
            '"totalTokens":30,"cost":{"total":0.0123}},"stopReason":"end_turn"}}\n'
        )

        token_count, metadata = _parse_agent_usage("omp", stdout)

        assert token_count == 42                                       # 12 + 30
        assert abs(float(metadata["total_cost_usd"]) - 0.0133) < 1e-9  # 0.001 + 0.0123
        assert metadata["input_tokens"] == "30"                        # 10 + 20
        assert metadata["output_tokens"] == "7"                        # 2 + 5
        # provider/model/stop reflect the final turn (state, not a sum)
        assert metadata["provider"] == "mlx"
        assert metadata["model"] == "final.gguf"
        assert metadata["stop_reason"] == "end_turn"

    def test_parse_omp_usage_malformed_lines_skipped(self):
        from retort.playpen.local_runner import _parse_agent_usage

        stdout = (
            "not json at all\n"
            "{bad json}\n"
            '{"type":"message_end","message":{"provider":"p","model":"m",'
            '"usage":{"input":5,"output":5,"totalTokens":10,'
            '"cost":{"total":0.005}},"stopReason":"stop"}}\n'
        )

        token_count, metadata = _parse_agent_usage("omp", stdout)

        assert token_count == 10
        assert metadata["provider"] == "p"

    def test_parse_omp_usage_captures_openrouter_reconcile_fields(self):
        from retort.playpen.local_runner import _parse_agent_usage

        # Two assistant turns (two responseIds), routed to two upstreams.
        stdout = (
            '{"type":"message_end","message":{"provider":"openrouter",'
            '"model":"deepseek/deepseek-v3.2","responseId":"gen-aaa",'
            '"upstreamProvider":"Baidu","usage":{"input":10,"output":2,'
            '"totalTokens":12,"cost":{"total":0.001}},"stopReason":"stop"}}\n'
            '{"type":"message_end","message":{"provider":"openrouter",'
            '"model":"deepseek/deepseek-v3.2","responseId":"gen-bbb",'
            '"upstreamProvider":"DeepSeek","usage":{"input":20,"output":5,'
            '"totalTokens":30,"cost":{"total":0.0123}},"stopReason":"end_turn"}}\n'
        )

        token_count, metadata = _parse_agent_usage("omp", stdout)

        # per-run token/cost summed across the two turns
        assert token_count == 42                                       # 12 + 30
        assert abs(float(metadata["total_cost_usd"]) - 0.0133) < 1e-9  # 0.001 + 0.0123
        # every generation id captured, in order, for per-run reconcile
        assert metadata["openrouter_generation_ids"] == "gen-aaa,gen-bbb"
        assert metadata["omp_assistant_turns"] == "2"
        # explicit sum provenance mirrors total_cost_usd
        assert abs(float(metadata["omp_cost_sum_all_turns"]) - 0.0133) < 1e-9
        # distinct upstreams recorded for reproducibility
        assert metadata["upstream_provider"] == "Baidu,DeepSeek"

    def test_parse_omp_usage_no_reconcile_fields_for_local(self):
        # Local omp (no responseId/upstream) must not gain OpenRouter keys.
        from retort.playpen.local_runner import _parse_agent_usage

        stdout = (
            '{"type":"message_end","message":{"provider":"llama.cpp","model":"m",'
            '"usage":{"input":5,"output":5,"totalTokens":10,'
            '"cost":{"total":0.0}},"stopReason":"stop"}}\n'
        )
        _, metadata = _parse_agent_usage("omp", stdout)
        assert "openrouter_generation_ids" not in metadata
        assert "upstream_provider" not in metadata


class TestLocalRunnerCodexHarness:
    def _profile(self, **kwargs):
        from retort.config.schema import LocalAgentConfig

        return LocalAgentConfig(harness="codex", **kwargs)

    def test_builds_codex_command_with_profile_model(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"codex": self._profile(model="gpt-5.6-terra")},
        )
        stack = StackConfig(language="python", agent="codex", framework="fastapi")
        task = TaskSpec(name="plain", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task, tmp_path)

        assert cmd[:6] == [
            "codex", "exec", "--json", "--ephemeral", "--sandbox",
            "workspace-write",
        ]
        assert cmd[cmd.index("--cd") + 1] == str(tmp_path)
        assert cmd[cmd.index("--model") + 1] == "gpt-5.6-terra"
        assert "You are working in python." in cmd[-1]

    def test_parse_codex_usage_uses_final_cumulative_event(self):
        """The legacy `payload`/`token_count` envelope is still tolerated.

        NOTE: this originally asserted ``output_tokens == "13"`` (8 + 5), i.e.
        that reasoning tokens are ADDITIONAL to output. They are not — OpenAI's
        docs state reasoning tokens "are billed as output tokens" and the usage
        object nests ``reasoning_tokens`` inside ``output_tokens``. Summing them
        overstates the billable output, so the expectation is corrected to 8.
        """
        from retort.playpen.local_runner import _parse_agent_usage

        stdout = (
            '{"type":"event_msg","payload":{"type":"token_count","info":'
            '{"total_token_usage":{"input_tokens":12,"cached_input_tokens":3,'
            '"output_tokens":4,"reasoning_output_tokens":2,"total_tokens":18}}}}\n'
            '{"type":"event_msg","payload":{"type":"token_count","info":'
            '{"total_token_usage":{"input_tokens":30,"cached_input_tokens":10,'
            '"output_tokens":8,"reasoning_output_tokens":5,"total_tokens":43}}}}\n'
        )

        token_count, metadata = _parse_agent_usage("codex", stdout)

        assert token_count == 43
        assert metadata["input_tokens"] == "30"
        assert metadata["cache_read_input_tokens"] == "10"
        assert metadata["output_tokens"] == "8"       # reasoning already inside
        assert metadata["reasoning_output_tokens"] == "5"


class TestLocalInferenceCost:
    """Tests for LocalInferenceCost cost model and LocalRunner integration."""

    def _make_cost(self, **kwargs):
        from retort.config.schema import LocalInferenceCost
        defaults = dict(
            cost_per_kwh=0.20,
            power_watts=210.0,
            hardware_cost_usd=550.0,
            amortization_months=36,
            utilization_fraction=0.25,
        )
        defaults.update(kwargs)
        return LocalInferenceCost(**defaults)

    def test_effective_cost_per_second_positive(self):
        cost = self._make_cost()
        assert cost.effective_cost_per_second() > 0

    def test_effective_cost_per_second_components(self):
        cost = self._make_cost(
            cost_per_kwh=0.20,
            power_watts=210.0,
            hardware_cost_usd=0.0,  # no hardware → only electricity
            amortization_months=36,
            utilization_fraction=0.25,
        )
        expected = (210.0 / 1000.0) * 0.20 / 3600.0
        assert abs(cost.effective_cost_per_second() - expected) < 1e-12

    def test_cost_for_run_scales_with_duration(self):
        cost = self._make_cost()
        cost_60s = cost.cost_for_run(60.0)
        cost_120s = cost.cost_for_run(120.0)
        assert abs(cost_120s - 2 * cost_60s) < 1e-12

    def test_effective_cost_per_token_zero_tokens(self):
        cost = self._make_cost()
        assert cost.effective_cost_per_token(0, 60.0) == 0.0

    def test_effective_cost_per_token_formula(self):
        cost = self._make_cost()
        duration, tokens = 120.0, 50000
        expected = cost.cost_for_run(duration) / tokens
        assert abs(cost.effective_cost_per_token(tokens, duration) - expected) < 1e-15

    def test_local_runner_computes_cost_when_no_api_cost(self, tmp_path):
        """LocalRunner with local_inference_cost fills metadata when agent reports no cost."""
        from unittest.mock import patch, MagicMock
        from retort.playpen.local_runner import LocalRunner

        lc = self._make_cost()
        runner = LocalRunner(work_dir=tmp_path, local_inference_cost=lc)

        stack = StackConfig(language="python", agent="claude-code", framework="fastapi")
        task = TaskSpec(name="t", description="d", prompt="hi")
        env_id = runner.provision(stack, task)

        fake_result = MagicMock()
        fake_result.returncode = 0
        fake_result.stdout = "{}"   # agent reports no cost
        fake_result.stderr = ""

        with patch("retort.playpen.local_runner._run_with_progress_guard",
                   _fake_guard(fake_result.stdout, fake_result.stderr, fake_result.returncode)):
            artifacts = runner.execute(env_id, stack, task)

        assert "total_cost_usd" in artifacts.metadata
        assert float(artifacts.metadata["total_cost_usd"]) > 0
        expected = lc.cost_for_run(60.0)
        assert abs(float(artifacts.metadata["total_cost_usd"]) - expected) < 1e-10

    def test_local_runner_does_not_override_api_cost(self, tmp_path):
        """When agent reports a non-zero cost, local_inference_cost is not applied."""
        from unittest.mock import patch, MagicMock
        import json as _json
        from retort.playpen.local_runner import LocalRunner

        lc = self._make_cost()
        runner = LocalRunner(work_dir=tmp_path, local_inference_cost=lc)

        stack = StackConfig(language="python", agent="claude-code", framework="fastapi")
        task = TaskSpec(name="t", description="d", prompt="hi")
        env_id = runner.provision(stack, task)

        agent_payload = _json.dumps({"total_cost_usd": 0.042, "usage": {}})
        fake_result = MagicMock()
        fake_result.returncode = 0
        fake_result.stdout = agent_payload
        fake_result.stderr = ""

        with patch("retort.playpen.local_runner._run_with_progress_guard",
                   _fake_guard(fake_result.stdout, fake_result.stderr, fake_result.returncode)):
            artifacts = runner.execute(env_id, stack, task)

        assert abs(float(artifacts.metadata["total_cost_usd"]) - 0.042) < 1e-10

    def test_local_runner_stores_effective_cost_per_token(self, tmp_path):
        """When tokens are reported and local cost computed, effective_cost_per_token is stored."""
        from unittest.mock import patch, MagicMock
        import json as _json
        from retort.playpen.local_runner import LocalRunner

        lc = self._make_cost()
        runner = LocalRunner(work_dir=tmp_path, local_inference_cost=lc)

        stack = StackConfig(language="python", agent="claude-code", framework="fastapi")
        task = TaskSpec(name="t", description="d", prompt="hi")
        env_id = runner.provision(stack, task)

        # Agent reports token counts but no API cost (local model)
        agent_payload = _json.dumps({"usage": {"output_tokens": 1000}})
        fake_result = MagicMock()
        fake_result.returncode = 0
        fake_result.stdout = agent_payload
        fake_result.stderr = ""

        with patch("retort.playpen.local_runner._run_with_progress_guard",
                   _fake_guard(fake_result.stdout, fake_result.stderr, fake_result.returncode)):
            artifacts = runner.execute(env_id, stack, task)

        assert "effective_cost_per_token" in artifacts.metadata
        ept = float(artifacts.metadata["effective_cost_per_token"])
        assert ept > 0
        expected = lc.effective_cost_per_token(1000, 60.0)
        assert abs(ept - expected) < 1e-15


class TestHarnessFollowsModel:
    """The agent is the same variable as the model: a single `model` factor
    (no separate `agent` factor) routes to the right harness."""

    def test_harness_for_model_inference(self):
        from retort.playpen.local_runner import _harness_for_model

        assert _harness_for_model("gemini-2.5-pro") == "gemini"
        assert _harness_for_model("gemini-2.5-flash") == "gemini"
        assert _harness_for_model("claude-opus-4-8") == "claude-code"
        assert _harness_for_model("claude-fable-5") == "claude-code"
        assert _harness_for_model("opus") == "claude-code"   # short alias
        assert _harness_for_model("") == "claude-code"

    def test_gemini_model_routes_to_gemini_without_agent_factor(self, tmp_path):
        # No agent factor, no local_agents profile — just model=gemini-2.5-pro.
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(work_dir=tmp_path)
        stack = StackConfig(
            language="go", agent="unknown", framework="stdlib",
            extra={"model": "gemini-2.5-pro"},
        )
        task = TaskSpec(name="t", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task)

        assert cmd[:2] == ["gemini", "--yolo"]
        assert cmd[cmd.index("--model") + 1] == "gemini-2.5-pro"
        assert runner._resolve_harness(stack) == "gemini"

    def test_claude_model_routes_to_claude_code_without_agent_factor(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(work_dir=tmp_path)
        stack = StackConfig(
            language="rust", agent="unknown", framework="stdlib",
            extra={"model": "claude-opus-4-8"},
        )
        task = TaskSpec(name="t", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task)

        assert cmd[0] == "claude"
        assert cmd[cmd.index("--model") + 1] == "claude-opus-4-8"
        assert runner._resolve_harness(stack) == "claude-code"

    def test_local_agent_profile_overrides_model_inference(self, tmp_path):
        # An explicit omp profile still wins even though the model name would
        # otherwise be claude-routed — local/custom models need the override.
        from retort.config.schema import LocalAgentConfig
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"qwen-local": LocalAgentConfig(harness="omp")},
        )
        stack = StackConfig(
            language="go", agent="qwen-local", framework="stdlib",
            extra={"model": "moe"},
        )
        assert runner._resolve_harness(stack) == "omp"


def test_model_cli_args_fast_mode_strips_suffix_and_sets_setting():
    """A '-fast' model level → base model id + fastMode setting (not a model id)."""
    from retort.playpen.local_runner import _model_cli_args
    args = _model_cli_args("opus-4.8-fast")
    assert "--model" in args
    assert args[args.index("--model") + 1] == "claude-opus-4-8"  # suffix stripped
    assert "claude-opus-4-8-fast" not in args
    assert "--settings" in args
    assert '{"fastMode": true}' in args


def test_model_cli_args_non_fast_has_no_settings():
    from retort.playpen.local_runner import _model_cli_args
    assert _model_cli_args("claude-opus-4-6") == ["--model", "claude-opus-4-6"]
    assert _model_cli_args("") == []


def test_effort_cli_args_named_levels_emit_flag():
    from retort.playpen.local_runner import EFFORT_LEVELS, _effort_cli_args
    for level in ("low", "medium", "high", "xhigh", "max"):
        assert _effort_cli_args(level) == ["--effort", level]
    assert set(EFFORT_LEVELS) == {"default", "low", "medium", "high", "xhigh", "max"}


def test_effort_cli_args_default_passes_no_flag():
    """'default' means *omit* --effort — the CLI's own choice, which is what every
    run before exp-49 used. Collapsing it into a named level would mislabel history."""
    from retort.playpen.local_runner import _effort_cli_args
    assert _effort_cli_args("default") == []
    assert _effort_cli_args("") == []


def test_effort_cli_args_rejects_unknown_level():
    """A typo'd level must fail loudly, not silently run at the default — a
    silently-ignored tuning parameter is this project's most expensive bug class."""
    import pytest as _pytest
    from retort.playpen.local_runner import _effort_cli_args
    with _pytest.raises(ValueError, match="unknown effort level"):
        _effort_cli_args("maximum")


def test_build_agent_command_includes_effort_flag():
    """The effort factor reaches the actual claude invocation."""
    from retort.playpen.local_runner import LocalRunner
    runner = LocalRunner()
    task = TaskSpec(name="t", description="d", prompt="build it")
    stack = StackConfig(
        language="python", agent="claude-code", framework="fastapi",
        extra={"model": "claude-opus-5", "effort": "high", "prompt": "none"},
    )
    cmd = runner._build_agent_command(stack, task, Path("/tmp"))
    assert "--effort" in cmd
    assert cmd[cmd.index("--effort") + 1] == "high"

    stack.extra["effort"] = "default"
    assert "--effort" not in runner._build_agent_command(stack, task, Path("/tmp"))


def test_claude_agent_is_isolated_from_host_mcp_plugins_and_user_config():
    """The agent under test must not inherit the host's MCP servers / plugins / CLAUDE.md.

    Before 2026-09-29 it loaded 418 MCP tools (incl. Gmail and ruvnet-brain) and the
    owner's ~/.claude/CLAUDE.md — none of it part of the measured stack.
    """
    from retort.playpen.local_runner import LocalRunner
    runner = LocalRunner()
    task = TaskSpec(name="t", description="d", prompt="build it")
    stack = StackConfig(
        language="python", agent="claude-code", framework="fastapi",
        extra={"model": "claude-sonnet-5-5", "effort": "low", "prompt": "none"},
    )
    cmd = runner._build_agent_command(stack, task, Path("/tmp"))
    assert "--strict-mcp-config" in cmd
    assert cmd[cmd.index("--mcp-config") + 1] == '{"mcpServers":{}}'
    assert cmd[cmd.index("--setting-sources") + 1] == "project,local"
    assert "--bare" not in cmd  # --bare also drops OAuth, breaking subscription auth


def test_usage_limit_detection_and_artifact_flag():
    """Usage/rate-limit signatures are recognised; ordinary failures are not."""
    from retort.playpen.local_runner import _USAGE_LIMIT_RE
    from retort.playpen.runner import RunArtifacts
    for hit in ["Claude usage limit reached", "429 Too Many Requests",
                "rate_limit_error", "your limit will reset at 3pm"]:
        assert _USAGE_LIMIT_RE.search(hit), hit
    for miss in ["compilation failed", "AssertionError: expected 3", "panic: nil"]:
        assert not _USAGE_LIMIT_RE.search(miss), miss
    assert RunArtifacts(metadata={"usage_limited": "true"}).usage_limited
    assert not RunArtifacts(metadata={}).usage_limited


class TestLocalRunnerOpencodeHarness:
    def _profile(self, **kwargs):
        from retort.config.schema import LocalAgentConfig

        return LocalAgentConfig(harness="opencode", **kwargs)

    def test_builds_opencode_command_with_model_factor(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"oc": self._profile()},
        )
        stack = StackConfig(
            language="python",
            agent="oc",
            framework="stdlib",
            extra={"model": "openrouter/z-ai/glm-5.2"},
        )
        task = TaskSpec(name="plain", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task)

        # `--pure` is load-bearing (without it opencode hangs headless);
        # `--print-logs` routes diagnostic logs to stderr for failure analysis.
        assert cmd[:6] == ["opencode", "run", "--pure", "--print-logs", "--format", "json"]
        assert cmd[cmd.index("--model") + 1] == "openrouter/z-ai/glm-5.2"
        assert "You are working in python." in cmd[-1]

    def test_builds_opencode_command_passes_workspace_dir(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"oc": self._profile(model="openrouter/z-ai/glm-5.2")},
        )
        stack = StackConfig(language="go", agent="oc", framework="stdlib")
        task = TaskSpec(name="plain", description="d", prompt="hi")

        cmd = runner._build_agent_command(stack, task, tmp_path)

        # opencode resolves its workspace from --dir, not the subprocess cwd.
        assert "--dir" in cmd
        assert cmd[cmd.index("--dir") + 1] == str(tmp_path)

    def test_opencode_profile_resolves_harness(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"oc": self._profile()},
        )
        stack = StackConfig(
            language="python", agent="oc", framework="stdlib",
            extra={"model": "openrouter/z-ai/glm-5.2"},
        )
        assert runner._resolve_harness(stack) == "opencode"

    def test_writes_per_workspace_opencode_config(self, tmp_path):
        import json

        from retort.playpen.local_runner import LocalRunner

        runner = LocalRunner(
            work_dir=tmp_path,
            local_agents={"oc": self._profile()},
        )
        stack = StackConfig(
            language="python", agent="oc", framework="stdlib",
            extra={"model": "openrouter/z-ai/glm-5.2"},
        )
        ws = tmp_path / "ws"
        ws.mkdir()
        runner._write_opencode_config(ws, stack)

        cfg = json.loads((ws / "opencode.json").read_text())
        # model registered under the openrouter provider, prefix stripped.
        assert "z-ai/glm-5.2" in cfg["provider"]["openrouter"]["models"]
        # permissions granted so headless runs aren't auto-denied. The decisive one
        # is external_directory: opencode treats the temp workspace as "external" and
        # otherwise asks→denies access, aborting the run with no code.
        perm = cfg["permission"]
        assert perm["external_directory"] == {"*": "allow"}
        assert perm["read"] == "allow" and perm["bash"] == "allow"

    def test_opencode_db_path_beside_workspace(self, tmp_path):
        from retort.playpen.local_runner import LocalRunner

        work = tmp_path / "work"
        runner = LocalRunner(work_dir=work)
        ws = work / "env123"
        ws.mkdir(parents=True)

        db_path = runner._opencode_db_path(ws)

        # Set via OPENCODE_DB (relocates only the db; auth/config stay default, no
        # seeding). Db dir is beside (not inside) the workspace so it isn't
        # scored/archived; its parent dir is created.
        assert db_path == work / "env123.ocdata" / "opencode.db"
        assert ws not in db_path.parents
        assert db_path.parent.is_dir()

    def test_parse_opencode_usage_sums_across_steps(self):
        from retort.playpen.local_runner import _parse_agent_usage

        # opencode emits one step_finish per assistant step carrying THAT step's
        # cost + tokens; per-run usage is the sum across steps.
        stdout = (
            '{"type":"step_start"}\n'
            '{"type":"text","part":{"text":"working"}}\n'
            '{"type":"step_finish","part":{"cost":0.001,"tokens":'
            '{"total":100,"input":80,"output":20,"reasoning":0,'
            '"cache":{"read":10,"write":5}}}}\n'
            '{"type":"step_finish","part":{"cost":0.002,"tokens":'
            '{"total":200,"input":150,"output":50,"reasoning":0,'
            '"cache":{"read":30,"write":0}}}}\n'
        )

        token_count, metadata = _parse_agent_usage("opencode", stdout)

        assert token_count == 300                                       # 100 + 200
        assert abs(float(metadata["total_cost_usd"]) - 0.003) < 1e-9    # 0.001 + 0.002
        assert metadata["input_tokens"] == "230"                        # 80 + 150
        assert metadata["output_tokens"] == "70"                        # 20 + 50
        assert metadata["cache_read_input_tokens"] == "40"              # 10 + 30
        assert metadata["cache_creation_input_tokens"] == "5"           # 5 + 0

    def test_parse_opencode_usage_malformed_lines_skipped(self):
        from retort.playpen.local_runner import _parse_agent_usage

        stdout = (
            "not json at all\n"
            "{bad json}\n"
            '{"type":"step_finish","part":{"cost":0.005,"tokens":'
            '{"total":10,"input":5,"output":5,"cache":{"read":0,"write":0}}}}\n'
        )

        token_count, metadata = _parse_agent_usage("opencode", stdout)

        assert token_count == 10
        assert metadata["total_cost_usd"] == "0.005"

    def test_parse_opencode_usage_no_steps_returns_zero(self):
        from retort.playpen.local_runner import _parse_opencode_usage

        assert _parse_opencode_usage('{"type":"step_start"}\n') == (0, {})
        assert _parse_opencode_usage("not json") == (0, {})


def test_build_env_exports_context_threshold(tmp_path, monkeypatch):
    """A stack preset's `context_threshold` is exported as LCM_CONTEXT_THRESHOLD
    (the Hermes lcm compaction point) so the setting rides in the stack/provenance
    instead of a manual env var."""
    from retort.playpen.local_runner import LocalRunner
    from retort.playpen.runner import StackConfig

    monkeypatch.delenv("LCM_CONTEXT_THRESHOLD", raising=False)
    runner = LocalRunner(work_dir=tmp_path)

    class _SM:
        presets = {"m80": {"context_threshold": 0.9}, "m35": {}}
        serving = {}

    runner.stack_manager = _SM()

    # preset carries the field -> env var set
    env = runner._build_env(
        StackConfig(language="rust", agent="hermes-local", framework="", extra={"stack": "m80"})
    )
    assert env["LCM_CONTEXT_THRESHOLD"] == "0.9"

    # preset without the field -> not set
    env2 = runner._build_env(
        StackConfig(language="go", agent="hermes-local", framework="", extra={"stack": "m35"})
    )
    assert "LCM_CONTEXT_THRESHOLD" not in env2

    # no stack manager -> no crash, not set
    runner.stack_manager = None
    env3 = runner._build_env(
        StackConfig(language="go", agent="hermes-local", framework="", extra={"stack": "m80"})
    )
    assert "LCM_CONTEXT_THRESHOLD" not in env3


def test_build_env_exports_preset_lcm_map(tmp_path, monkeypatch):
    """A preset's `lcm:` map is exported as LCM_<KEY> env vars (exp-119: fresh-tail
    token cap + large-output stubbing); booleans become true/false, None is skipped."""
    from retort.playpen.local_runner import LocalRunner, _lcm_env
    from retort.playpen.runner import StackConfig

    for k in ("LCM_FRESH_TAIL_MAX_TOKENS", "LCM_LARGE_OUTPUT_EXTERNALIZATION_ENABLED"):
        monkeypatch.delenv(k, raising=False)
    assert _lcm_env(None) == {}
    assert _lcm_env({"fresh_tail_max_tokens": 65536, "LCM_X": "y", "skip": None,
                     "large_output_externalization_enabled": True, "off": False}) == {
        "LCM_FRESH_TAIL_MAX_TOKENS": "65536", "LCM_X": "y",
        "LCM_LARGE_OUTPUT_EXTERNALIZATION_ENABLED": "true", "LCM_OFF": "false"}

    runner = LocalRunner(work_dir=tmp_path)

    class _SM:
        presets = {"p": {"context_threshold": 0.9,
                         "lcm": {"fresh_tail_max_tokens": 65536,
                                 "large_output_externalization_enabled": True}}}
        serving = {}

    runner.stack_manager = _SM()
    env = runner._build_env(
        StackConfig(language="rust", agent="hermes-local", framework="", extra={"stack": "p"})
    )
    assert env["LCM_CONTEXT_THRESHOLD"] == "0.9"
    assert env["LCM_FRESH_TAIL_MAX_TOKENS"] == "65536"
    assert env["LCM_LARGE_OUTPUT_EXTERNALIZATION_ENABLED"] == "true"


def test_hermes_context_engine_problem(tmp_path, monkeypatch):
    """exp-119: hermes-lcm refuses a group/other-readable lcm.db and Hermes silently
    falls back to its built-in compressor -- the preflight must catch it."""
    from retort.playpen.local_runner import _hermes_context_engine_problem

    monkeypatch.delenv("LCM_DATABASE_PATH", raising=False)
    cfg = tmp_path / "config.yaml"
    assert _hermes_context_engine_problem(str(cfg)) is None          # no config
    cfg.write_text("context:\n  engine: compressor\n")
    assert _hermes_context_engine_problem(str(cfg)) is None          # not lcm
    cfg.write_text("context:\n  engine: lcm\n")
    assert "missing" in _hermes_context_engine_problem(str(cfg))     # no plugin dir
    (tmp_path / "plugins" / "hermes-lcm").mkdir(parents=True)
    assert _hermes_context_engine_problem(str(cfg)) is None          # no db yet: fine
    db = tmp_path / "lcm.db"
    db.write_bytes(b"")
    db.chmod(0o644)
    assert "chmod 600" in _hermes_context_engine_problem(str(cfg))
    db.chmod(0o600)
    assert _hermes_context_engine_problem(str(cfg)) is None


def test_graphify_prompt_injection():
    """tooling:graphify tells the agent to consult graphify-out/ before editing."""
    from retort.playpen.local_runner import _build_agent_prompt
    from retort.playpen.runner import StackConfig
    stack = StackConfig(language="python", agent="claude-code", framework="none",
                        extra={"tooling": "graphify"})
    p = _build_agent_prompt(stack)
    assert "graphify-out/" in p and "GRAPH_REPORT.md" in p and "graphify query" in p
    # none/beads must NOT get the graphify text
    none_stack = StackConfig(language="python", agent="claude-code", framework="none")
    assert "graphify" not in _build_agent_prompt(none_stack)


import shutil as _sh  # noqa: E402


@pytest.mark.skipif(_sh.which("graphify") is None, reason="graphify not installed")
def test_graphify_hook_builds_graph(tmp_path):
    """The pre-run hook extracts an offline AST graph of the seeded code into
    graphify-out/ (graph.json + GRAPH_REPORT.md)."""
    from retort.playpen.graphify_hook import build_graph
    (tmp_path / "app").mkdir()
    (tmp_path / "app" / "m.py").write_text(
        "class Book:\n    def d(self): return 1\ndef mk(): return Book()\n")
    (tmp_path / "app" / "api.py").write_text(
        "from app.m import Book, mk\ndef create(): return mk()\n")
    stats = build_graph(tmp_path)
    assert stats and stats["nodes"] > 0 and stats["files"] == 2
    assert (tmp_path / "graphify-out" / "graph.json").is_file()
    assert (tmp_path / "graphify-out" / "GRAPH_REPORT.md").is_file()


def test_agent_consulted_cross_agent(tmp_path):
    """agent_consulted detects tool/artifact use across agents: claude in
    _agent_stdout.log, hermes in _hermes_session.jsonl; None when no transcript."""
    from retort.playpen.local_runner import agent_consulted
    # no transcript → can't tell
    assert agent_consulted(tmp_path, "graphify") is None
    # hermes-style transcript
    (tmp_path / "_hermes_session.jsonl").write_text(
        '{"role":"assistant","tool_calls":[{"function":{"name":"read_file",'
        '"arguments":"{\\"path\\":\\"GRAPH_REPORT.md\\"}"}}]}\n')
    assert agent_consulted(tmp_path, "GRAPH_REPORT.md", "graphify") is True
    assert agent_consulted(tmp_path, "beads", "clj-kondo") is False
    # claude-style stdout also checked
    (tmp_path / "_agent_stdout.log").write_text('{"type":"assistant"} ran graphify query\n')
    assert agent_consulted(tmp_path, "graphify query") is True


def test_hermes_usage_records_turns(tmp_path):
    """Local runs must record a turn count: Hermes reports `api_calls` (one per
    model round-trip), the equivalent of claude-code's num_turns. Without it the
    local stacks can't be compared on the steps axis that versions-blog.md shows
    drives time and cost (exp-49 prerequisite)."""
    import json as _json
    from retort.playpen.local_runner import _parse_hermes_usage
    (tmp_path / ".hermes_usage.json").write_text(_json.dumps({
        "total_tokens": 775514, "api_calls": 28, "model": "qwen", "completed": True}))
    tokens, meta = _parse_hermes_usage(tmp_path)
    assert tokens == 775514
    assert meta["num_turns"] == "28"


def test_effective_stack_is_recorded_per_run(tmp_path):
    """Each run must archive the stack it ACTUALLY ran on, post-reload.

    Regression: the experiment-level provenance.json is written once, before any
    cell, while the serving stack reloads per cell — so its agent_config recorded
    whatever the previous experiment left behind (an exp-49 smoke run recorded
    exp-47's gpt-oss/131072 while actually running the 35B at 262144).
    """
    import json as _json
    import yaml as _yaml
    from retort.playpen.local_runner import LocalRunner

    hermes_cfg = tmp_path / "hermes.yaml"
    hermes_cfg.write_text(_yaml.safe_dump(
        {"model": "Qwen3.6-35B-A3B", "context_length": 262144, "max_turns": 200}
    ))

    class _Mgr:
        serving = {"hermes_config": str(hermes_cfg)}
        presets = {"m35": {"model": "Qwen3.6-35B-A3B", "context_length": 262144,
                           "context_threshold": 0.9, "sampling": {"temperature": 0.6}}}

    runner = LocalRunner(stack_manager=_Mgr())
    ws = tmp_path / "ws"
    ws.mkdir()
    runner._write_effective_stack(ws, "m35")

    data = _json.loads((ws / "_effective_stack.json").read_text())
    assert data["preset"] == "m35"
    assert data["hermes"]["max_turns"] == 200          # the cap that was silently 30
    assert data["hermes"]["context_length"] == 262144
    assert data["preset_config"]["context_threshold"] == 0.9


def test_effective_stack_file_does_not_count_as_agent_progress():
    """It is retort's own bookkeeping — counting it would defeat the no-write guard."""
    from retort.playpen.local_runner import _PROGRESS_SKIP_FILES
    assert "_effective_stack.json" in _PROGRESS_SKIP_FILES


def test_write_effective_stack_never_raises(tmp_path):
    """Bookkeeping must not be able to abort a run."""
    from retort.playpen.local_runner import LocalRunner

    class _Broken:
        @property
        def serving(self):
            raise RuntimeError("boom")

    runner = LocalRunner(stack_manager=_Broken())
    runner._write_effective_stack(tmp_path, "m80")   # must not raise


def test_codex_usage_parses_the_real_cli_format():
    """VERIFIED against codex-cli 0.145.0 output.

    Regression: the original parser expected a `payload` wrapper and a
    `token_count` event. The CLI emits neither — usage rides on a top-level
    `turn.completed`. Against real output it returned 0 tokens and 0 turns, so
    every Codex run would have recorded as free and effortless and then won every
    cheapest-qualifying ranking.
    """
    from retort.playpen.local_runner import _parse_codex_usage

    real = "\n".join([
        '{"type": "thread.started", "thread_id": "abc"}',
        '{"type": "turn.started"}',
        '{"type": "item.completed", "item": {"id": "item_0", "type": "agent_message"}}',
        '{"type": "turn.completed", "usage": {"input_tokens": 30425,'
        ' "cached_input_tokens": 24064, "cache_write_input_tokens": 0,'
        ' "output_tokens": 103, "reasoning_output_tokens": 40}}',
    ])
    total, meta = _parse_codex_usage(real, "gpt-5.6-luna")

    assert "num_turns" not in meta   # codex turns are NOT Claude turns
    assert meta["codex_items"] == "1"
    assert meta["input_tokens"] == "30425"
    assert meta["cache_read_input_tokens"] == "24064"
    # output already includes reasoning — must not be summed
    assert meta["output_tokens"] == "103"
    # total must not double-count reasoning (30425 + 103, not + 40 again)
    assert total == 30528
    # cost computed at list price, NOT left as $0
    assert float(meta["total_cost_usd"]) > 0
    assert meta["cost_basis"] == "list-price-per-token"


def test_codex_usage_unknown_model_leaves_cost_absent():
    """Better a missing cost than a fabricated one that wins rankings."""
    from retort.playpen.local_runner import _parse_codex_usage

    line = ('{"type": "turn.completed", "usage": {"input_tokens": 100,'
            ' "cached_input_tokens": 0, "output_tokens": 10,'
            ' "reasoning_output_tokens": 0}}')
    _, meta = _parse_codex_usage(line, "some-unreleased-model")
    assert "total_cost_usd" not in meta


def test_xhigh_is_a_valid_effort_level():
    """`claude --help` lists xhigh; exp-49's sweep omitted it because retort did."""
    from retort.playpen.local_runner import EFFORT_LEVELS, _effort_cli_args
    assert "xhigh" in EFFORT_LEVELS
    assert _effort_cli_args("xhigh") == ["--effort", "xhigh"]


def test_cross_vendor_effort_levels_exclude_default():
    """`default` is not a shared operating point: the CLIs pick different defaults
    (Claude near `high`; Codex Terra `medium`, Sol `low`)."""
    from retort.playpen.local_runner import CROSS_VENDOR_EFFORT_LEVELS
    assert CROSS_VENDOR_EFFORT_LEVELS == ("low", "medium", "high", "xhigh", "max")
    assert "default" not in CROSS_VENDOR_EFFORT_LEVELS
    assert "ultra" not in CROSS_VENDOR_EFFORT_LEVELS   # no Claude counterpart


def test_codex_command_carries_the_effort_level():
    """Codex has no --effort flag; the level is a config key via -c.

    Regression: the effort factor was silently ignored for codex cells, so a
    design claiming to sweep it actually ran everything at the model's default.
    """
    from retort.playpen.local_runner import LocalRunner
    from retort.config.schema import LocalAgentConfig

    runner = LocalRunner(local_agents={"codex": LocalAgentConfig(
        harness="codex", model="gpt-5.6-terra")})
    stack = StackConfig(language="python", agent="codex", framework="fastapi",
                        extra={"effort": "xhigh", "prompt": "none"})
    task = TaskSpec(name="t", description="d", prompt="build it")
    cmd = runner._build_agent_command(stack, task, Path("/tmp"))
    assert "-c" in cmd
    assert "model_reasoning_effort=xhigh" in cmd

    # default => no override, so the model's own default applies
    stack.extra["effort"] = "default"
    assert "model_reasoning_effort=default" not in runner._build_agent_command(
        stack, task, Path("/tmp"))


@pytest.mark.real_venv
def test_python_workspace_gets_a_venv_with_python_on_path(tmp_path):
    """A python run must find a bare `python`, not just Homebrew's `python3`.

    Regression: agents inherited the raw host env, where macOS provides only
    `python3`. The fastest recorded run of ALL THREE tasks — two vendors, three
    models — spent a turn on `command not found: python` and a retry. That is a
    property of the machine being charged to the model. Worse, `pip install`
    against a Homebrew interpreter fails with externally-managed-environment, so
    whether an agent could install a dependency at all came down to whether it
    happened to build its own venv first.
    """
    from retort.playpen.local_runner import LocalRunner

    work = tmp_path / "work"
    runner = LocalRunner(work_dir=work)
    stack = StackConfig(language="python", agent="claude-code", framework="flask")
    task = TaskSpec(name="t", description="d", prompt="build it")

    env_id = runner.provision(stack, task)
    env_dir = work / env_id
    venv_python = env_dir / "venv" / "bin" / "python"
    assert venv_python.exists(), "python workspace was provisioned without a venv"

    env = runner._build_env(stack, env_dir)
    assert env["VIRTUAL_ENV"] == str(env_dir / "venv")
    assert env["PATH"].split(":")[0] == str(env_dir / "venv" / "bin")


@pytest.mark.real_venv
def test_non_python_workspace_gets_no_venv(tmp_path):
    """Only python pays the venv-creation cost."""
    from retort.playpen.local_runner import LocalRunner

    work = tmp_path / "work"
    runner = LocalRunner(work_dir=work)
    stack = StackConfig(language="go", agent="claude-code", framework="stdlib")
    task = TaskSpec(name="t", description="d", prompt="build it")

    env_id = runner.provision(stack, task)
    assert not (work / env_id / "venv").exists()
    env = runner._build_env(stack, work / env_id)
    assert "VIRTUAL_ENV" not in env


def test_venv_is_excluded_from_progress_fingerprint(tmp_path):
    """pip writing thousands of files must not read as the agent making progress.

    `.venv` was skipped but plain `venv` was not — so an agent that built a venv
    (some did) looked productive to the stall detector and sailed past the
    no-write guard even if it never wrote a line of code.
    """
    from retort.playpen.local_runner import _progress_fingerprint

    ws = tmp_path / "ws"
    (ws / "venv" / "lib").mkdir(parents=True)
    (ws / "venv" / "lib" / "thing.py").write_text("x = 1\n")
    before = _progress_fingerprint(ws)

    (ws / "venv" / "lib" / "more.py").write_text("y = 2\n")  # more venv churn
    assert _progress_fingerprint(ws) == before, "venv/ leaked into the fingerprint"

    (ws / "app.py").write_text("real work\n")  # actual agent output
    assert _progress_fingerprint(ws) != before


def test_venv_is_not_archived(tmp_path):
    """Archiving a venv wastes ~17 MB per python run AND copies a broken venv.

    A copied venv's scripts still point at the original playpen path, so
    activating it during a rescore silently fails. Excluding it makes the scorer
    fall back to building a fresh, working one.
    """
    from retort.run.workspace import _ignore_archive_noise

    skipped = _ignore_archive_noise("/w", ["venv", ".venv", "app.py", "node_modules"])
    assert "venv" in skipped and ".venv" in skipped
    assert "app.py" not in skipped


def test_hook_debris_is_not_archived():
    """Agent/editor plugins write their own state into the playpen.

    `.swarm/`, `.claude-flow/` and a 1.5 MB `ruvector.db` per run are not the
    model's work and retort does not use any of them, but they were being copied
    into the archive — where a scorer walking the tree sees files no agent wrote.
    49 such directories had accumulated across the experiments/ tree.
    """
    from retort.run.workspace import _ignore_archive_noise

    names = [".swarm", ".claude-flow", "ruvector.db", ".hive-mind", "main.rs"]
    skipped = _ignore_archive_noise("/w", names)
    assert set(names) - {"main.rs"} <= skipped
    assert "main.rs" not in skipped


def test_refuses_to_run_an_agent_outside_the_playpen_root(tmp_path, monkeypatch):
    """A workspace outside the root is a startup failure, not a silent success.

    Regression from a real incident: an agent ran with cwd=$HOME and wrote a
    complete bookshop implementation into the home directory — ~/README.md still
    reads "# Book Collection REST API", beside app.go, books.db and several
    project dirs. Nothing failed, because the writes SUCCEEDED. The harness
    aborts a run that writes NOTHING but had no guard against writing to the
    WRONG PLACE, which is worse: pointed at the repo, a coding agent could edit
    src/, experiments/ or master.db and corrupt results rather than just litter.
    """
    from retort.playpen import local_runner as lr

    root = tmp_path / "work"
    root.mkdir(parents=True, exist_ok=True)

    # inside the root: fine
    good = root / "retort-abc"
    good.mkdir()
    lr._assert_inside_playpen_root(good, root, what="test")

    # outside the root: refused, and the message says where it expected to be
    outside = tmp_path / "somewhere-else"
    outside.mkdir()
    with pytest.raises(RuntimeError, match="outside the playpen root"):
        lr._assert_inside_playpen_root(outside, root, what="test")


def test_refuses_home_and_system_directories_explicitly(tmp_path, monkeypatch):
    """$HOME and / are named, not merely 'outside the root'.

    The actual incident wrote to $HOME. If a future root were ever mis-derived
    such that $HOME resolved *inside* it, the relative-path check alone would
    pass — so home and the system roots are refused on their own.
    """
    from retort.playpen import local_runner as lr

    # root = "/" so the relative-path check would PASS for both of these; they
    # must be refused on their own account.
    with pytest.raises(RuntimeError, match="home or system directory"):
        lr._assert_inside_playpen_root(Path.home(), Path("/"), what="test")
    # /tmp is a symlink to /private/tmp on macOS — resolving first hid it
    with pytest.raises(RuntimeError, match="home or system directory"):
        lr._assert_inside_playpen_root(Path("/tmp"), Path("/"), what="test")


def test_playpen_root_honours_retort_home(tmp_path, monkeypatch):
    """RETORT_HOME relocates the root, so the guard is testable and the runtime
    directory can be moved without patching code."""
    from retort.playpen import local_runner as lr

    monkeypatch.setenv("RETORT_HOME", str(tmp_path / "elsewhere"))
    root = lr._playpen_root()
    assert root == tmp_path / "elsewhere" / "work"
    assert root.is_dir()


def test_rescore_never_times_runs_in_parallel():
    """`runtime` is wall-clock, so N workers time each other's load.

    docs/runtime-measurement.md refuses to measure on a busy machine — and a
    parallel rescore is a busy machine we created ourselves. Measured on exp-60:
    one rust cell read 264 ms inline and 152 ms under a 2-way rescore, a 42%
    swing from contention alone, silently overwriting the DB value.
    """
    import inspect

    from retort.commands import scoring

    src = inspect.getsource(scoring.rescore.callback)
    guard = src.split('if "runtime" in metrics and workers > 1:', 1)
    assert len(guard) == 2, "the runtime serialization guard is gone"
    assert "workers = 1" in guard[1].split("if workers <= 1:", 1)[0]


def test_swift_build_dir_is_not_archived():
    """`.build` is not merely large — a copied one actively breaks the next build.

    Swift's ModuleCache bakes ABSOLUTE paths into precompiled modules, so a
    .build carried to a new location fails with "missing required module
    'SwiftShims'". Same failure mode as a copied venv, and it slipped past both
    the name list and the startswith("_") rule because of the leading dot.
    """
    from retort.run.workspace import _ignore_archive_noise

    skipped = _ignore_archive_noise("/w", [".build", "Sources", "Package.swift"])
    assert ".build" in skipped
    assert "Sources" not in skipped and "Package.swift" not in skipped


def test_the_repair_attempt_is_not_seeded_with_a_poisoned_build_tree(tmp_path):
    """A second chance that cannot compile is not a second chance.

    Measured on exp-60's swift cell: the agent's code builds clean in 2.9s, but
    the repair playpen was seeded with attempt 1's .build — whose ModuleCache
    points at attempt 1's playpen path — so attempt 2 could never build and every
    metric recorded 0.0. The repair seeding now uses the same filter as
    archiving.
    """
    from retort.run.workspace import _seed_repair_workspace

    prior_dir = tmp_path / "prior"
    (prior_dir / ".build" / "ModuleCache").mkdir(parents=True)
    (prior_dir / ".build" / "ModuleCache" / "SwiftShims.pcm").write_text("pinned")
    (prior_dir / "node_modules" / "left-pad").mkdir(parents=True)
    (prior_dir / "Sources").mkdir()
    (prior_dir / "Sources" / "main.swift").write_text("print(1)")
    (prior_dir / "Package.swift").write_text("// manifest")

    env = tmp_path / "env"
    env.mkdir()
    _seed_repair_workspace(
        env, {"dir": prior_dir, "status": "failed", "req_cov": 0.5}, None)

    assert (env / "Sources" / "main.swift").exists(), "source must be carried over"
    assert (env / "Package.swift").exists()
    assert not (env / ".build").exists(), "a path-pinned build tree was copied"
    assert not (env / "node_modules").exists()


def test_codex_runs_get_a_fresh_codex_home_with_only_auth(tmp_path, monkeypatch):
    """Codex must not see the owner's config.toml / AGENTS.md / MCP / memories.

    exp-57..60 agents called ruvnet-brain / ruflo ~240 times via the owner's
    config; `--ignore-user-config` still loads AGENTS.md, so the home is replaced.
    """
    from retort.playpen.local_runner import LocalRunner, _make_clean_codex_home
    real = tmp_path / "real-codex"
    real.mkdir()
    (real / "auth.json").write_text("{}")
    (real / "config.toml").write_text("[mcp_servers.ruflo]\n")
    (real / "AGENTS.md").write_text("use ruflo")
    home = _make_clean_codex_home(tmp_path / "work" / "r1.codex-home", real)
    assert sorted(p.name for p in home.iterdir()) == ["auth.json"]
    assert (home / "auth.json").resolve() == (real / "auth.json").resolve()

    runner = LocalRunner(work_dir=tmp_path / "work")
    assert runner._codex_home_for("r1") == home  # beside the playpen, not in it
    assert home.parent == runner.work_dir and home.name != "r1"


def test_stall_guard_counts_agent_activity_files_as_progress(tmp_path):
    """A slow agent that prints nothing and writes no workspace file, but updates its
    session store each turn (Hermes oneshot), must not be killed as stalled.

    exp-89 (2026-10-19): ThinkingCap made a tool call every 2-4 min and was killed at
    exactly the 25-min stall limit because neither stdout nor the workspace moved.
    """
    import sys as _sys
    from retort.playpen.local_runner import _run_with_progress_guard
    ws = tmp_path / "ws"; ws.mkdir()
    store = tmp_path / "state.db-wal"
    # Silent child that touches the "session store" every 0.3 s for ~2.5 s.
    code = ("import time,pathlib; p=pathlib.Path(%r)\n"
            "for _ in range(8):\n    p.write_text(str(time.time())); time.sleep(0.3)" % str(store))
    rc, _, _, elapsed, reason = _run_with_progress_guard(
        [_sys.executable, "-c", code], cwd=ws, env={}, hard_wall_secs=30,
        stall_secs=1, poll_secs=0.5, activity_paths=(store,))
    assert reason is None and rc == 0

    # The same silent child WITHOUT the activity path is (correctly) killed as stalled.
    rc, _, _, _, reason = _run_with_progress_guard(
        [_sys.executable, "-c", code.replace("p.write_text(str(time.time()))", "pass")],
        cwd=ws, env={}, hard_wall_secs=30, stall_secs=1, poll_secs=0.5)
    assert reason == "stall"


def test_hermes_activity_paths_point_at_its_session_store(tmp_path):
    from retort.playpen.local_runner import _agent_activity_paths
    paths = _agent_activity_paths("hermes", {"HERMES_HOME": str(tmp_path)})
    assert tmp_path / "state.db-wal" in paths
    assert _agent_activity_paths("claude-code", {}) == ()


def test_claude_cost_basis_is_recorded_and_flagged():
    """#57: a CLI that does not know a model id prices it at costBasis 'unknown'."""
    import json as _json
    from retort.playpen.local_runner import _parse_claude_usage
    def result(basis):
        return _json.dumps({"type": "result", "total_cost_usd": 0.07, "num_turns": 1,
                            "usage": {"input_tokens": 2, "output_tokens": 4},
                            "modelUsage": {"claude-haiku-5-5": {"costBasis": basis}}})
    assert _parse_claude_usage(result("list"))[1]["cost_basis"] == "list"
    assert _parse_claude_usage(result("unknown"))[1]["cost_basis"] == "unknown"
    assert "cost_basis" not in _parse_claude_usage(_json.dumps({"type": "result", "usage": {}}))[1]


def test_every_cost_basis_a_runner_writes_for_list_pricing_counts_as_verified():
    # exp-92: the codex path writes "list-price-per-token", and #57's check accepted only
    # "list", so every codex row was flagged cost_unverified and dropped from the board.
    from retort.run.persist import VERIFIED_COST_BASES
    assert {"list", "list-price-per-token"} <= VERIFIED_COST_BASES
    assert "unknown" not in VERIFIED_COST_BASES
