"""Tests for the language-toolchain preflight."""

from __future__ import annotations

import subprocess

from retort.playpen.toolchains import (
    ensure_toolchains,
    format_report,
    required_toolchains,
)


class TestRequiredToolchains:
    def test_maps_known_languages(self):
        tcs = required_toolchains(["go", "rust", "csharp"])
        probes = {t.probe for t in tcs}
        assert probes == {"go", "cargo", "dotnet"}

    def test_is_case_insensitive_and_dedups_shared_probe(self):
        # typescript + javascript both probe `node` -> one entry; TS uppercased.
        tcs = required_toolchains(["TypeScript", "javascript"])
        assert [t.probe for t in tcs] == ["node"]

    def test_ignores_unknown_languages(self):
        assert required_toolchains(["go", "cobol", "whitespace"]) == [
            t for t in required_toolchains(["go"])
        ]

    def test_aliases_resolve(self):
        assert required_toolchains(["ts"])[0].probe == "node"
        assert required_toolchains(["c#"])[0].probe == "dotnet"


class TestEnsureToolchains:
    def test_present_toolchain_not_installed(self):
        calls = []

        def runner(*a, **k):  # should never be called
            calls.append(a)
            return subprocess.CompletedProcess(a, 0, "", "")

        statuses = ensure_toolchains(
            ["go"], install=True, runner=runner, which=lambda p: "/usr/bin/" + p
        )
        assert len(statuses) == 1
        assert statuses[0].present and not statuses[0].installed
        assert calls == []  # nothing installed because it was already present

    def test_missing_toolchain_is_installed(self, monkeypatch):
        monkeypatch.setattr("sys.platform", "darwin")
        monkeypatch.setattr("shutil.which", lambda p: "/opt/homebrew/bin/brew" if p == "brew" else None)

        seen = {"go": False}
        installed_cmds = []

        def runner(argv, **k):
            installed_cmds.append(argv)
            seen["go"] = True  # after install, go appears on PATH
            return subprocess.CompletedProcess(argv, 0, "ok", "")

        def which(p):
            if p == "go":
                return "/opt/homebrew/bin/go" if seen["go"] else None
            return None

        statuses = ensure_toolchains(["go"], install=True, runner=runner, which=which)
        assert statuses[0].present and statuses[0].installed
        assert installed_cmds == [["brew", "install", "go"]]

    def test_install_failure_records_error_and_does_not_raise(self, monkeypatch):
        monkeypatch.setattr("sys.platform", "darwin")
        monkeypatch.setattr("shutil.which", lambda p: "/opt/homebrew/bin/brew" if p == "brew" else None)

        def runner(argv, **k):
            return subprocess.CompletedProcess(argv, 1, "", "brew: formula broke")

        statuses = ensure_toolchains(
            ["rust"], install=True, runner=runner, which=lambda p: None
        )
        assert statuses[0].present is False
        assert statuses[0].installed is False
        assert "broke" in statuses[0].error

    def test_install_false_only_reports(self):
        ran = []
        statuses = ensure_toolchains(
            ["go"],
            install=False,
            runner=lambda *a, **k: ran.append(a),
            which=lambda p: None,
        )
        assert statuses[0].present is False
        assert ran == []

    def test_no_package_manager_records_error(self, monkeypatch):
        monkeypatch.setattr("sys.platform", "sunos5")
        statuses = ensure_toolchains(
            ["go"], install=True, runner=lambda *a, **k: None, which=lambda p: None
        )
        assert statuses[0].present is False
        assert "package manager" in statuses[0].error

    def test_runner_oserror_is_caught(self, monkeypatch):
        monkeypatch.setattr("sys.platform", "darwin")
        monkeypatch.setattr("shutil.which", lambda p: "/opt/homebrew/bin/brew" if p == "brew" else None)

        def runner(argv, **k):
            raise OSError("brew vanished")

        statuses = ensure_toolchains(
            ["go"], install=True, runner=runner, which=lambda p: None
        )
        assert statuses[0].present is False
        assert "brew vanished" in statuses[0].error


class TestFormatReport:
    def test_lines_reflect_state(self):
        statuses = ensure_toolchains(["go"], install=False, which=lambda p: "/bin/go")
        present_line = format_report(statuses, installed_action=False)[0]
        assert "present" in present_line and "Go" in present_line

        missing = ensure_toolchains(["go"], install=False, which=lambda p: None)
        missing_line = format_report(missing, installed_action=False)[0]
        assert "missing" in missing_line


def test_systems_language_toolchains_registered():
    """C/C++/Objective-C/Swift toolchain entries + aliases (for the more-languages experiment)."""
    from retort.playpen.toolchains import TOOLCHAINS, required_toolchains
    for lang, probe in [("c", "clang"), ("cpp", "clang++"), ("objc", "clang"), ("swift", "swift")]:
        assert lang in TOOLCHAINS, lang
        assert TOOLCHAINS[lang].probe == probe
    for alias, canon in [("c++", "cpp"), ("cxx", "cpp"), ("objective-c", "objc")]:
        assert TOOLCHAINS[alias] is TOOLCHAINS[canon]
    tcs = required_toolchains(["swift", "c", "c++", "python"])
    labels = {t.label for t in tcs}
    assert any("Swift" in l for l in labels) and any("C++" in l for l in labels)


class TestLeanTaskToolchain:
    """elan puts working-looking `lean`/`lake` proxies on PATH that fail until a default
    toolchain is set; a probe on PATH is not enough (exp-106 had no Lean at all)."""

    def _lean_env(self, *, default_set: bool):
        state = {"default": default_set, "cmds": []}

        def runner(argv, **k):
            state["cmds"].append(list(argv))
            if argv[:2] == ["elan", "default"]:
                state["default"] = True
                return subprocess.CompletedProcess(argv, 0, "", "")
            if argv[0] in ("lean", "lake"):
                rc = 0 if state["default"] else 1
                return subprocess.CompletedProcess(argv, rc, "", "" if rc == 0 else
                                                   "error: no default toolchain configured")
            return subprocess.CompletedProcess(argv, 0, "", "")

        return state, runner

    def test_working_lean_is_present_and_untouched(self):
        state, runner = self._lean_env(default_set=True)
        s = ensure_toolchains(["lean"], install=True, runner=runner, which=lambda p: "/x/" + p)
        assert s[0].present and not s[0].installed
        assert state["cmds"] == [["lean", "--version"]]          # only the check ran

    def test_proxy_without_default_toolchain_is_set_up(self):
        state, runner = self._lean_env(default_set=False)
        s = ensure_toolchains(["lean"], install=True, runner=runner, which=lambda p: "/x/" + p)
        assert s[0].present and s[0].installed and s[0].error is None
        assert ["elan", "default", "stable"] in state["cmds"]
        assert ["lake", "--version"] in state["cmds"]             # toolchain fetched in preflight

    def test_dry_run_reports_unset_default_as_missing(self):
        state, runner = self._lean_env(default_set=False)
        s = ensure_toolchains(["lean"], install=False, runner=runner, which=lambda p: "/x/" + p)
        assert not s[0].present and "setup needed" in s[0].error
        assert ["elan", "default", "stable"] not in state["cmds"]

    def test_missing_elan_is_brew_installed_then_set_up(self, monkeypatch):
        monkeypatch.setattr("sys.platform", "darwin")
        monkeypatch.setattr("shutil.which", lambda p: "/opt/homebrew/bin/brew" if p == "brew" else None)
        state, inner = self._lean_env(default_set=False)
        installed = {"elan": False}

        def runner(argv, **k):
            if argv[:2] == ["brew", "install"]:
                installed["elan"] = True
            return inner(argv, **k)

        def which(p):
            return "/opt/homebrew/bin/" + p if installed["elan"] and p in ("lake", "lean", "elan") else None

        s = ensure_toolchains(["lean"], install=True, runner=runner, which=which)
        assert s[0].present and s[0].installed
        assert state["cmds"][0] == ["brew", "install", "elan-init"]
        assert ["elan", "default", "stable"] in state["cmds"]


def test_task_yaml_toolchains_reach_the_task_spec(tmp_path):
    from retort.playpen.task_loader import _load_from_dir

    (tmp_path / "task.yaml").write_text("name: t\nprompt: p\ntoolchains: [lean]\n")
    assert _load_from_dir(tmp_path).toolchains == ("lean",)
    (tmp_path / "task.yaml").write_text("name: t\nprompt: p\n")
    assert _load_from_dir(tmp_path).toolchains == ()


def test_plausibility_task_declares_lean():
    from retort.playpen.task_loader import _load_bundled

    assert "lean" in _load_bundled("plausibility-from-docs").toolchains


def test_plausibility_prerelease_is_frozen_beside_the_release_task():
    """2026-12-17: plausibility-from-docs moved to the v0.1.0 docs (ADRs 1-21, 43 requirements);
    the docs exp-106..113 ran on stay bundled as plausibility-prerelease (ADRs 1-16, 35)."""
    import json

    from retort.playpen.task_loader import BUNDLED_TASKS_DIR, _load_bundled

    for name, adrs, reqs in (("plausibility-from-docs", 21, 43), ("plausibility-prerelease", 16, 35)):
        task = _load_bundled(name)
        assert task.name == name and "lean" in task.toolchains
        assert len(list((task.support_dir / "docs" / "adr").glob("*.md"))) == adrs
        req = json.loads((BUNDLED_TASKS_DIR / name / "REQUIREMENTS.json").read_text())
        assert req["task"] == name and len(req["requirements"]) == reqs
    # R1-R35 mean the same thing in both, so coverage on the common checklist stays comparable.
    old, new = (json.loads((BUNDLED_TASKS_DIR / n / "REQUIREMENTS.json").read_text())["requirements"]
                for n in ("plausibility-prerelease", "plausibility-from-docs"))
    assert new[:35] == old
