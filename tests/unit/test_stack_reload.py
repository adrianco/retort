"""Serving-backend selection (oMLX / llama.cpp / Swiftlet) in the stack manager."""

from __future__ import annotations

from pathlib import Path

import pytest

from retort.playpen.stack_reload import (
    LlamaCppStackManager,
    OmlxStackManager,
    SwiftletStackManager,
    make_stack_manager,
)


def _registry(tmp_path: Path, body: str) -> Path:
    p = tmp_path / "stacks.yaml"
    p.write_text(body)
    return p


def test_factory_selects_backend(tmp_path: Path):
    omlx = _registry(tmp_path, "serving: {backend: omlx}\npresets: {s1: {model: m}}\n")
    assert isinstance(make_stack_manager(omlx), OmlxStackManager)

    lc = tmp_path / "lc.yaml"
    lc.write_text("serving: {backend: llamacpp}\npresets: {s1: {model: m, gguf: r/x:Q4}}\n")
    assert isinstance(make_stack_manager(lc), LlamaCppStackManager)

    # default (no backend key) -> omlx
    d = tmp_path / "d.yaml"
    d.write_text("serving: {}\npresets: {s1: {model: m}}\n")
    assert isinstance(make_stack_manager(d), OmlxStackManager)

    sw = tmp_path / "sw.yaml"
    sw.write_text("serving: {backend: swiftlet}\npresets: {s1: {model: m, qpack: /q}}\n")
    assert isinstance(make_stack_manager(sw), SwiftletStackManager)

    bad = tmp_path / "bad.yaml"
    bad.write_text("serving: {backend: nope}\npresets: {s1: {model: m}}\n")
    with pytest.raises(ValueError, match="unknown serving.backend"):
        make_stack_manager(bad)


def test_llamacpp_launch_cmd_hf_repo(tmp_path: Path):
    reg = _registry(tmp_path,
        "serving: {backend: llamacpp, host: 127.0.0.1, port: 8080, ngl: 999}\n"
        "presets:\n"
        "  laguna:\n"
        "    model: Laguna-XS-2.1\n"
        "    gguf: poolside/Laguna-XS-2.1-GGUF:Q4_K_M\n"
        "    context_length: 262144\n"
        "    sampling: {temperature: 0.6, top_p: 0.95, top_k: 20, repetition_penalty: 1.0}\n")
    m = make_stack_manager(reg)
    cmd = m._launch_cmd(m.presets["laguna"], "127.0.0.1", 8080)
    # HF repo:quant -> -hf (auto-download), served under the alias
    assert "-hf" in cmd and "poolside/Laguna-XS-2.1-GGUF:Q4_K_M" in cmd
    assert cmd[cmd.index("--alias") + 1] == "Laguna-XS-2.1"
    assert "--jinja" in cmd                                   # tool calls via template
    assert cmd[cmd.index("-ngl") + 1] == "999"               # Metal offload
    assert cmd[cmd.index("-c") + 1] == "262144"              # context length
    assert cmd[cmd.index("--temp") + 1] == "0.6"             # sampling as launch defaults
    assert cmd[cmd.index("--repeat-penalty") + 1] == "1.0"


def test_llamacpp_launch_cmd_local_gguf(tmp_path: Path):
    reg = _registry(tmp_path,
        "serving: {backend: llamacpp}\n"
        "presets: {m1: {model: mymodel, gguf: /models/foo.gguf}}\n")
    m = make_stack_manager(reg)
    cmd = m._launch_cmd(m.presets["m1"], "127.0.0.1", 8080)
    # a .gguf path -> -m (local file), not -hf
    assert "-m" in cmd and "/models/foo.gguf" in cmd
    assert "-hf" not in cmd


def test_llamacpp_preset_serve_flags_follow_shared_ones_and_change_the_signature(tmp_path: Path):
    """exp-104: one routed design serves Qwen4 plain AND with MTP from one llama.cpp backend."""
    from retort.playpen.stack_reload import _sig
    reg = _registry(tmp_path,
        "serving: {backend: llamacpp, serve_flags: [--flash-attn, 'on']}\n"
        "presets:\n"
        "  plain: {model: q4, gguf: /m/q4.gguf}\n"
        "  mtp: {model: q4, gguf: /m/q4.gguf, serve_flags: [--spec-type, draft-mtp, --spec-draft-n-max, 3]}\n")
    m = make_stack_manager(reg)
    cmd = m._launch_cmd(m.presets["mtp"], "127.0.0.1", 8080)
    assert cmd[-6:] == ["--flash-attn", "on", "--spec-type", "draft-mtp", "--spec-draft-n-max", "3"]
    assert "--spec-type" not in m._launch_cmd(m.presets["plain"], "127.0.0.1", 8080)
    # differing ONLY in serve flags must still restart the server
    assert _sig(m.presets["plain"]) != _sig(m.presets["mtp"])


def _swiftlet_registry(tmp_path: Path, extra_serving: str = "", extra_preset: str = "") -> Path:
    p = tmp_path / "sw.yaml"
    p.write_text(
        "serving:\n"
        "  backend: swiftlet\n"
        "  swiftlet_bin: /opt/swiftlet-server\n"
        "  host: 127.0.0.1\n"
        "  port: 8080\n"
        "  upstream_port: 8081\n"
        f"{extra_serving}"
        "presets:\n"
        "  sw35:\n"
        "    model: Qwen3.6-35B-A3B\n"
        "    qpack: /Volumes/models/q35-qpack\n"
        "    cache_gb: 12\n"
        "    context_length: 262144\n"
        f"{extra_preset}"
    )
    return p


def test_swiftlet_launch_cmd(tmp_path: Path):
    m = make_stack_manager(_swiftlet_registry(tmp_path))
    cmd = m._launch_cmd(m.presets["sw35"], 8081)
    assert cmd[0] == "/opt/swiftlet-server"
    assert cmd[cmd.index("--model") + 1] == "/Volumes/models/q35-qpack"
    # swiftlet-server takes the INTERNAL port; the shim owns the one Hermes uses
    assert cmd[cmd.index("--port") + 1] == "8081"
    assert cmd[cmd.index("--cache-gb") + 1] == "12"


def test_swiftlet_shim_fronts_the_public_port(tmp_path: Path):
    """Hermes must reach the shim, never swiftlet-server directly."""
    m = make_stack_manager(_swiftlet_registry(tmp_path))
    cmd = m._shim_cmd(m.presets["sw35"], "127.0.0.1", 8080, 8081)
    assert "retort.playpen.swiftlet_shim" in cmd
    assert cmd[cmd.index("--listen-port") + 1] == "8080"
    assert cmd[cmd.index("--upstream-port") + 1] == "8081"
    # the shim advertises the design's model id, not Swiftlet's arch string
    assert cmd[cmd.index("--model-name") + 1] == "Qwen3.6-35B-A3B"


def test_swiftlet_refuses_sampling_it_cannot_enforce(tmp_path: Path):
    """The temp-1.0 lesson, enforced in code.

    swiftlet-server has no sampling flags, so a declared `sampling:` block would be
    silently ignored and the run would be published at Swiftlet's built-in 0.7/0.8
    while provenance claimed otherwise.
    """
    reg = _swiftlet_registry(tmp_path, extra_preset="    sampling: {temperature: 0.6}\n")
    m = make_stack_manager(reg)
    with pytest.raises(ValueError, match="cannot enforce sampling"):
        m._check_sampling(m.presets["sw35"])


def test_swiftlet_sampling_override_is_explicit(tmp_path: Path):
    reg = _swiftlet_registry(
        tmp_path,
        extra_serving="  allow_unenforced_sampling: true\n",
        extra_preset="    sampling: {temperature: 0.6}\n",
    )
    m = make_stack_manager(reg)
    m._check_sampling(m.presets["sw35"])  # acknowledged -> warns, does not raise


def test_cache_gb_change_forces_a_reload(tmp_path: Path):
    """The expert-cache sweep is the reason this backend exists.

    Without cache_gb in the signature, consecutive cells at different budgets would
    reuse the first server and the whole sweep would silently measure one setting.
    """
    from retort.playpen.stack_reload import _sig
    base = {"model": "m", "qpack": "/q", "context_length": 262144}
    assert _sig({**base, "cache_gb": 8}) != _sig({**base, "cache_gb": 24})
    assert _sig({**base, "cache_gb": 8}) == _sig({**base, "cache_gb": 8})


def test_swiftlet_prompt_tokens_parse_from_its_own_log(tmp_path: Path):
    """peak_prompt_tokens must understand Swiftlet's log line, not oMLX's."""
    log = tmp_path / "serving.log"
    log.write_text(
        "[chatcmpl-1a2b3c4d] 21806 prompt + 238 generated, prefill 12.4s, 7.30 tok/s\n"
        "[chatcmpl-2b3c4d5e] 88358 prompt + 412 generated, prefill 44.1s, 6.90 tok/s\n"
    )
    reg = _swiftlet_registry(tmp_path, extra_serving=f"  log: {log}\n")
    m = make_stack_manager(reg)
    assert m.peak_prompt_tokens(0) == 88358


def test_hermes_max_turns_is_written_from_the_workspace(tmp_path):
    """Hermes' turn cap must agree with the workspace's `playpen.max_turns`.

    Regression: Hermes takes max_turns from its config file (it has no CLI flag),
    so it ran at whatever the file said — 30 — while workspaces declared 200.
    provenance.json recorded both values without flagging the disagreement, and a
    local run needing >30 turns was truncated and scored as a model failure.
    """
    import yaml as _yaml
    from retort.playpen.stack_reload import OmlxStackManager

    hermes_cfg = tmp_path / "hermes.yaml"
    hermes_cfg.write_text(_yaml.safe_dump({
        "model": "old-model", "context_length": 131072, "max_turns": 30,
        "providers": {"mlxlocal": {"default_model": "old-model", "models": {}}},
    }))
    registry = tmp_path / "stacks.yaml"
    registry.write_text(_yaml.safe_dump({
        "serving": {"hermes_config": str(hermes_cfg)},
        "presets": {"m35": {"model": "Qwen3.6-35B-A3B", "context_length": 262144}},
    }))

    mgr = OmlxStackManager(registry)
    mgr.agent_max_turns = 200
    mgr._ensure_hermes_model("Qwen3.6-35B-A3B", 262144, mgr.agent_max_turns)

    cfg = _yaml.safe_load(hermes_cfg.read_text())
    assert cfg["max_turns"] == 200, "hermes would silently cap runs at its own value"
    assert cfg["context_length"] == 262144
    assert cfg["model"] == "Qwen3.6-35B-A3B"


def test_hermes_max_turns_left_alone_when_unset(tmp_path):
    """agent_max_turns=None ⇒ don't touch the file's existing value."""
    import yaml as _yaml
    from retort.playpen.stack_reload import OmlxStackManager

    hermes_cfg = tmp_path / "hermes.yaml"
    hermes_cfg.write_text(_yaml.safe_dump({"model": "m", "max_turns": 45}))
    registry = tmp_path / "stacks.yaml"
    registry.write_text(_yaml.safe_dump({
        "serving": {"hermes_config": str(hermes_cfg)},
        "presets": {"p": {"model": "m"}},
    }))
    mgr = OmlxStackManager(registry)
    mgr._ensure_hermes_model("m", None, None)
    assert _yaml.safe_load(hermes_cfg.read_text())["max_turns"] == 45


def _fake_ps(monkeypatch, owners: dict[str, str]):
    """Stub lsof/ps/kill: ``owners`` maps pid -> command line holding the port."""
    import subprocess as sp

    from retort.playpen import stack_reload

    killed: list[str] = []

    def run(cmd, **kw):
        if cmd[0] == "lsof":
            return sp.CompletedProcess(cmd, 0, stdout="\n".join(owners), stderr="")
        if cmd[0] == "ps":
            return sp.CompletedProcess(cmd, 0, stdout=owners[cmd[-1]], stderr="")
        if cmd[0] == "kill":
            killed.append(cmd[-1])
            return sp.CompletedProcess(cmd, 0, stdout="", stderr="")
        raise AssertionError(cmd)

    monkeypatch.setattr(stack_reload.subprocess, "run", run)
    monkeypatch.setattr(stack_reload.time, "sleep", lambda s: None)
    return killed


def test_kill_port_refuses_to_kill_a_foreign_process(tmp_path: Path, monkeypatch):
    # 2026-11-12: port 8080 was held by an unrelated user app (WirePod).
    m = make_stack_manager(_registry(tmp_path,
        "serving: {backend: llamacpp, port: 8080}\npresets: {s1: {model: m, gguf: /x.gguf}}\n"))
    killed = _fake_ps(monkeypatch, {"2354": "/Applications/WirePod.app/Contents/MacOS/chipper"})
    with pytest.raises(RuntimeError, match="not a model server"):
        m._kill_port()
    assert killed == []


def test_kill_port_kills_our_own_server(tmp_path: Path, monkeypatch):
    m = make_stack_manager(_registry(tmp_path,
        "serving: {backend: llamacpp, port: 8081}\npresets: {s1: {model: m, gguf: /x.gguf}}\n"))
    killed = _fake_ps(monkeypatch, {"77": "/opt/homebrew/bin/llama-server -m /x.gguf --port 8081"})
    m._kill_port()
    assert killed == ["77"]


def test_hermes_api_url_follows_serving_port(tmp_path: Path):
    import yaml

    hermes = tmp_path / "config.yaml"
    hermes.write_text(yaml.safe_dump({
        "model": "old",
        "providers": {"mlxlocal": {"api": "http://127.0.0.1:8080/v1", "models": {}}},
    }))
    m = make_stack_manager(_registry(tmp_path,
        "serving: {backend: llamacpp, host: 127.0.0.1, port: 8081, "
        f"hermes_config: {hermes}}}\npresets: {{s1: {{model: m, gguf: /x.gguf}}}}\n"))
    m._ensure_hermes_model("m", 262144)
    cfg = yaml.safe_load(hermes.read_text())
    assert cfg["providers"]["mlxlocal"]["api"] == "http://127.0.0.1:8081/v1"


def test_llamacpp_stack_writes_a_llamacpp_hermes_provider(tmp_path: Path):
    # Hermes v0.23.0 resolves `--provider llamacpp` to its own managed server unless
    # the config has a `providers.llamacpp` entry (#67).
    import yaml

    hermes = tmp_path / "config.yaml"
    hermes.write_text(yaml.safe_dump({
        "model": "old",
        "providers": {"mlxlocal": {"api": "http://127.0.0.1:8080/v1", "api_mode": "openai",
                                   "api_key": "local", "name": "MLX Local", "models": {}}},
    }))
    m = make_stack_manager(_registry(tmp_path,
        "serving: {backend: llamacpp, host: 127.0.0.1, port: 8081, "
        f"hermes_config: {hermes}}}\npresets: {{s1: {{model: m, gguf: /x.gguf}}}}\n"))
    m._ensure_hermes_model("Holo4", 262144)
    lc = yaml.safe_load(hermes.read_text())["providers"]["llamacpp"]
    assert lc["api"] == "http://127.0.0.1:8081/v1"
    assert lc["api_mode"] == "openai" and lc["default_model"] == "Holo4"
    assert lc["models"]["Holo4"]["context_length"] == 262144


def test_omlx_stack_does_not_add_a_llamacpp_provider(tmp_path: Path):
    import yaml

    hermes = tmp_path / "config.yaml"
    hermes.write_text(yaml.safe_dump({"providers": {"mlxlocal": {"api": "x", "models": {}}}}))
    m = make_stack_manager(_registry(tmp_path,
        f"serving: {{backend: omlx, hermes_config: {hermes}}}\npresets: {{s1: {{model: m}}}}\n"))
    m._ensure_hermes_model("m", None)
    assert "llamacpp" not in yaml.safe_load(hermes.read_text())["providers"]


def test_hermes_v052_config_gets_canonical_context_and_turns(tmp_path: Path):
    # Hermes v0.23.0 migrates root context_length/max_turns ONLY into empty slots,
    # so writing the root keys of a migrated config is a silent no-op.
    import yaml

    hermes = tmp_path / "config.yaml"
    hermes.write_text(yaml.safe_dump({
        "model": {"default": "old", "context_length": 131072},
        "agent": {"max_turns": 30},
        "providers": {"mlxlocal": {"api": "x", "models": {}}},
        "_config_version": 52,
    }))
    m = make_stack_manager(_registry(tmp_path,
        f"serving: {{backend: omlx, hermes_config: {hermes}}}\npresets: {{s1: {{model: m}}}}\n"))
    m._ensure_hermes_model("Holo4", 262144, max_turns=400)
    cfg = yaml.safe_load(hermes.read_text())
    assert cfg["model"] == {"default": "Holo4", "context_length": 262144}
    assert cfg["agent"]["max_turns"] == 400
    assert "context_length" not in cfg and "max_turns" not in cfg


def test_kill_port_asks_lsof_for_the_listener_only(tmp_path: Path, monkeypatch):
    # exp-96: `lsof -ti tcp:8081` also returned a Hermes gateway CLIENT of the server.
    import subprocess as sp

    from retort.playpen import stack_reload

    seen = []

    def run(cmd, **kw):
        seen.append(cmd)
        return sp.CompletedProcess(cmd, 0, stdout="", stderr="")

    monkeypatch.setattr(stack_reload.subprocess, "run", run)
    monkeypatch.setattr(stack_reload.time, "sleep", lambda s: None)
    m = make_stack_manager(_registry(tmp_path,
        "serving: {backend: llamacpp, port: 8081}\npresets: {s1: {model: m, gguf: /x.gguf}}\n"))
    m._kill_port()
    assert seen[0][:3] == ["lsof", "-ti", "tcp:8081"] and "-sTCP:LISTEN" in seen[0]


_LLAMA_LOG = """\
0.00.099.005 I srv    load_model: loading model '/m/Muse.gguf'
0.03.858.246 I slot print_timing: id  0 | task 0 | prompt eval time =     792.70 ms /   153 tokens (    5.18 ms per token,   193.01 tokens per second)
0.03.858.250 I slot print_timing: id  0 | task 0 |        eval time =      60.00 ms /     1 tokens (   60.00 ms per token,    16.67 tokens per second)
0.03.858.266 I slot      release: id  0 | task 0 | stop processing: n_tokens = 154, truncated = 0
1.10.184.289 I slot print_timing: id  0 | task 206 | prompt eval time =    2094.50 ms /   547 tokens (    3.83 ms per token,   261.16 tokens per second)
1.10.184.291 I slot print_timing: id  0 | task 206 |        eval time =    4785.99 ms /    82 tokens (   59.09 ms per token,    16.92 tokens per second)
1.10.184.292 I slot print_timing: id  0 | task 206 |       total time =    6880.49 ms /   629 tokens
1.10.184.677 I slot      release: id  0 | task 206 | stop processing: n_tokens = 16012, truncated = 0
1.11.000.000 I slot print_timing: id  0 | task 300 | prompt eval time =    100.00 ms /    10 tokens (...)
"""


def test_llama_call_readings_derive_the_prompt_from_the_release_line():
    """llama.cpp 1.x never logs a call's prompt size; the old `n_prompt_tokens`
    pattern matched nothing, so no llama.cpp run since exp-90 had a peak context.
    The prompt is end-of-call n_tokens minus that call's generated tokens (prompt
    eval counts only cache misses). A call cut off before release is dropped."""
    from retort.playpen.stack_reload import llama_call_readings

    calls = llama_call_readings(_LLAMA_LOG)
    assert [c["prompt"] for c in calls] == [153, 15930]
    assert calls[1]["generated"] == 82
    assert calls[1]["prefill_s"] == pytest.approx(2.0945)
    assert calls[1]["decode_s"] == pytest.approx(4.78599)


def test_llama_serving_stats_cover_only_this_run(tmp_path: Path):
    log = tmp_path / "serving.log"
    log.write_text(_LLAMA_LOG)
    lc = tmp_path / "lc.yaml"
    lc.write_text(f"serving: {{backend: llamacpp, log: {log}}}\npresets: {{s1: {{model: m, gguf: r/x:Q4}}}}\n")
    m = make_stack_manager(lc)
    assert m.peak_prompt_tokens(0) == 15930
    stats = m.serving_stats(0)
    assert stats == {"max_context_tokens": "15930", "serving_calls": "2",
                     "prefill_seconds": "2.9", "decode_seconds": "4.8"}
    # From an offset past the first call, only the later call counts.
    mark = _LLAMA_LOG.index("1.10.184.289")
    assert m.serving_stats(mark)["serving_calls"] == "1"
    # Nothing logged since the mark: no telemetry rather than a zero.
    assert m.serving_stats(len(_LLAMA_LOG)) == {}


def test_omlx_serving_stats_have_no_timing_split(tmp_path: Path):
    log = tmp_path / "serving.log"
    log.write_text("Chat completion: 88 tokens in 2.58s (52.0 tok/s), prompt: 21806, finish_reason=stop\n")
    reg = _registry(tmp_path, f"serving: {{backend: omlx, log: {log}}}\npresets: {{s1: {{model: m}}}}\n")
    assert make_stack_manager(reg).serving_stats(0) == {
        "max_context_tokens": "21806", "serving_calls": "1"}
