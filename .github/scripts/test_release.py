"""Test the release workflow against local Git repositories and simulated CI results."""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]


def workflow(name):
    return yaml.safe_load((ROOT / f".github/workflows/{name}.yml").read_text())


JOBS = workflow("release")["jobs"]
MANUAL = workflow("benchmark-manual")
BACKFILL = workflow("release-macos-backfill")["jobs"]
ACTION = yaml.safe_load((ROOT / ".github/actions/release-candidate/action.yml").read_text())
LOAD = ACTION["runs"]["steps"][-1]["run"]
GATES = ("All Tests Passed", "Lint Summary", "Security Summary")
MAC_RUNNER = ["self-hosted", "macOS", "ARM64"]
MAC_RUNNER_EXPR = ("${{ inputs.macos_runner == 'self-hosted' && "
                   "fromJSON('[\"self-hosted\",\"macOS\",\"ARM64\"]') || 'macos-latest' }}")
FRESH = "/.github/actions/fresh-mac-toolchains"
FRESH_IF = "inputs.macos_runner == 'self-hosted' && matrix.platform.os == 'macOS'"


class ReleaseChecks(unittest.TestCase):
    def test_release_actions_are_pinned(self):
        jobs = [*JOBS.values(), *BACKFILL.values(), *MANUAL["jobs"].values(), ACTION["runs"]]
        for job in jobs:
            for step in job.get("steps", []):
                action = step.get("uses")
                if action and not action.startswith("./"):
                    self.assertRegex(action, r"@[0-9a-f]{40}$")

    def test_hosted_record_jobs_call_python3(self):
        # These jobs set up no Python, and they only run after a real
        # publish, so a missing `python` would fail too late to retry cheaply.
        script = (ROOT / ".github/scripts/record_performance_docs.sh").read_text()
        steps = [*JOBS["benchmark-and-record"]["steps"], *MANUAL["jobs"]["record"]["steps"]]
        for text in [script, *(step.get("run", "") for step in steps)]:
            for line in text.splitlines():
                self.assertNotRegex(line.strip(), r"^python ")

    def test_mac_jobs_follow_the_runner_input_without_write_access(self):
        inputs = workflow("release")[True]["workflow_dispatch"]["inputs"]
        self.assertEqual(inputs["macos_runner"]["options"], ["hosted", "self-hosted"])
        self.assertEqual(inputs["macos_runner"]["default"], "hosted")
        self.assertEqual(workflow("release")["permissions"], {"contents": "read"})
        for name in ("build-wheels", "build-cli-binaries", "test-wheels"):
            job = JOBS[name]
            platforms = job["strategy"]["matrix"]["platform"]
            mac = [p["runner"] for p in platforms if p["os"] == "macOS"]
            self.assertEqual(mac, [MAC_RUNNER_EXPR])
            self.assertNotIn("permissions", job)
            self.assertNotIn("environment", job)
            self.assertMacStepsAreSafe(job["steps"])

    def assertMacStepsAreSafe(self, steps):
        uses = [step.get("uses", "") for step in steps]
        fresh = next(i for i, u in enumerate(uses) if u.endswith(FRESH))
        self.assertEqual(steps[fresh]["if"], FRESH_IF)
        for i, step in enumerate(steps):
            action = step.get("uses", "")
            if action.startswith("actions/checkout@"):
                self.assertIs(step["with"]["persist-credentials"], False)
            # Rust must come from the fresh homes, so set it up after.
            if action.startswith("dtolnay/rust-toolchain@"):
                self.assertGreater(i, fresh)
            # The Mac uses the pinned uv, not the runner's tool cache.
            if action.startswith("astral-sh/setup-uv@"):
                self.assertIn(step["if"], (
                    "matrix.platform.os == 'macOS' && inputs.macos_runner != 'self-hosted'",
                    "inputs.macos_runner != 'self-hosted' || matrix.platform.os != 'macOS'",
                ))
            # setup-python needs sudo, which the self-hosted Mac can't answer.
            if action.startswith("actions/setup-python@"):
                self.assertEqual(step["if"], "matrix.platform.os != 'macOS'")
            self.assertNotIn("secrets.", json.dumps(step))

        self.assertEqual(JOBS["measure"]["permissions"], {"contents": "read"})
        self.assertEqual(MANUAL["permissions"], {"contents": "read"})
        self.assertNotIn("permissions", MANUAL["jobs"]["benchmark"])
        self.assertEqual(MANUAL["jobs"]["record"]["if"], "inputs.record")
        record = JOBS["benchmark-and-record"]
        self.assertIn("measure", record["needs"])
        self.assertEqual(record["runs-on"], "ubuntu-latest")

    def test_backfill_uses_the_same_mac_runner(self):
        plan = BACKFILL["plan"]["steps"][0]["run"]
        self.assertEqual(BACKFILL["plan"]["steps"][0]["env"]["MACOS_RUNNER"], "${{ inputs.macos_runner }}")
        for choice, runner in (("hosted", "macos-latest"), ("self-hosted", MAC_RUNNER)):
            with tempfile.TemporaryDirectory() as tmp:
                output = Path(tmp) / "output"
                env = dict(os.environ, GITHUB_OUTPUT=str(output), VERSION="1.0.1",
                           PLATFORMS="macOS", PYTHONS="3.12", MACOS_RUNNER=choice)
                subprocess.run(["bash", "-c", plan], env=env, check=True, capture_output=True)
                matrices = dict(line.split("=", 1) for line in output.read_text().splitlines())
                for key in ("build_matrix", "test_matrix"):
                    with self.subTest(choice=choice, key=key):
                        self.assertEqual(json.loads(matrices[key])["platform"][0]["runner"], runner)
        for name in ("build-wheels", "test-wheels"):
            steps = BACKFILL[name]["steps"]
            self.assertMacStepsAreSafe(steps)
            # Old tags lack the action, so it comes from the workflow's commit.
            tooling = next(step for step in steps if step.get("with", {}).get("path") == ".release-tooling")
            self.assertEqual(tooling["with"]["ref"], "${{ github.sha }}")
            self.assertIn("./.release-tooling/.github/actions/fresh-mac-toolchains",
                          [step.get("uses") for step in steps])

    def test_publish_requires_all_artifacts(self):
        self.assertFalse(JOBS["check-quality"].get("continue-on-error"))
        self.assertEqual(JOBS["update-version"]["needs"], "check-quality")
        self.assertTrue(
            {"test-wheels", "build-cli-binaries", "build-sdist", "generate-changelog"}
            <= set(JOBS["release-ready"]["needs"])
        )
        self.assertIn("release-ready", JOBS["push-release"]["needs"])
        self.assertIn("release-ready", JOBS["dry-run-summary"]["needs"])
        for job in ("publish-pypi", "publish-crates"):
            self.assertIn("push-release", JOBS[job]["needs"])
        for job in ("push-release", "publish-pypi", "publish-crates"):
            self.assertEqual(JOBS[job]["if"], "${{ !inputs.dry_run }}")

    def test_ci_must_pass_on_dispatch_sha(self):
        # Feed recorded response shapes to the workflow shell without calling GitHub.
        script = JOBS["check-quality"]["steps"][0]["run"]
        good = {
            "id": 1, "head_sha": "abc", "event": "push",
            "status": "completed", "conclusion": "success",
        }
        passed = [{"name": name, "conclusion": "success"} for name in GATES]
        for runs, jobs, ok in [
            ([good], passed, True),
            ([dict(good, event="workflow_dispatch")], passed, True),
            # The hosted macOS job never got a runner: the run fails, its gate passes.
            ([dict(good, conclusion="failure")], passed, True),
            ([], passed, False),
            ([dict(good, head_sha="other")], passed, False),
            ([dict(good, event="pull_request")], passed, False),
            ([good, dict(good, id=2, status="in_progress", conclusion=None)], passed, False),
            ([good], [], False),
            ([good], [dict(job, conclusion="failure") for job in passed], False),
            ([good], [dict(job, conclusion="cancelled") for job in passed], False),
        ]:
            with self.subTest(runs=runs, jobs=jobs):
                env = dict(
                    os.environ,
                    GITHUB_SHA="abc",
                    GITHUB_REPOSITORY="test/repo",
                    GITHUB_REF_TYPE="branch",
                    RUNS=json.dumps({"workflow_runs": runs}),
                    JOBS=json.dumps({"jobs": jobs}),
                )
                stub = 'gh() { if [[ "$2" == */jobs* ]]; then echo "$JOBS"; else echo "$RUNS"; fi; }\n'
                result = subprocess.run(
                    ["bash", "-c", stub + script],
                    env=env,
                    capture_output=True,
                    text=True,
                )
                self.assertEqual(result.returncode == 0, ok, result.stderr)


class ReleaseCandidate(unittest.TestCase):
    prepare = ("bash", "scripts/prepare-release.sh", "1.0.1")
    push = ("bash", "scripts/push-release.sh", "1.0.1")

    def command(self, *args, cwd=None, ok=True):
        result = subprocess.run(
            args, cwd=cwd or self.source, env=self.env, text=True, capture_output=True
        )
        self.assertEqual(result.returncode == 0, ok, result.stderr)
        return result.stdout.strip()

    def commit(self, message):
        self.command(
            "git", "-c", "user.name=Test", "-c", "user.email=test@example.org",
            "commit", "--allow-empty", "-m", message,
        )

    def setUp(self):
        work = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.source, self.build = work / "source", work / "build"
        remote = work / "remote.git"
        self.env = dict(
            os.environ,
            RUNNER_TEMP=str(work),
            GITHUB_OUTPUT=str(work / "output"),
            GITHUB_REF="refs/heads/main",
            PATH=f"{work}:{os.environ['PATH']}",
        )
        # Stub dependency resolution only. Never push to the project's origin.
        for tool in ("cargo", "uv"):
            (work / tool).symlink_to("/bin/true")
        self.source.mkdir()
        self.command("git", "init", "-b", "main")
        for file in ("Cargo.toml", "pyproject.toml"):
            (self.source / file).write_text('version = "1.0.0"\n')
        (self.source / "README.md").write_text('jsonata-core = "1.0.0"\n')
        for file in ("Cargo.lock", "uv.lock"):
            (self.source / file).touch()
        (self.source / "CHANGELOG.md").write_text("## [Unreleased]\n\n### Fixed\n\n- Example\n")
        shutil.copytree(ROOT / "scripts", self.source / "scripts")
        self.command("git", "add", ".")
        self.commit("initial")
        self.command("git", "clone", "--bare", ".", remote)
        self.command("git", "remote", "add", "origin", remote.as_uri())
        self.before = self.command("git", "ls-remote", "origin")
        self.env["GITHUB_SHA"] = self.command("git", "rev-parse", "HEAD")
        self.command(*self.prepare)
        self.env["CANDIDATE"] = self.command("git", "rev-parse", "HEAD")
        (work / "candidate").mkdir()
        (work / "release.bundle").rename(work / "candidate/release.bundle")
        self.command("git", "clone", "--depth=1", remote.as_uri(), self.build)
        self.command("bash", "-c", LOAD, cwd=self.build)

    def test_dry_run_builds_new_commit_without_writing_refs(self):
        self.assertNotEqual(self.env["CANDIDATE"], self.env["GITHUB_SHA"])
        self.assertEqual(self.command("git", "ls-remote", "origin"), self.before)
        self.assertIn('jsonata-core = "1.0.1"', (self.build / "README.md").read_text())
        self.assertIn("## [1.0.1]", (self.build / "CHANGELOG.md").read_text())

    def test_same_tag_retry_and_stale_tag_rejection(self):
        self.command(*self.push, cwd=self.build)
        refs = self.command("git", "ls-remote", "origin")
        for ref in ("refs/heads/main", "refs/tags/v1.0.1^{}"):
            self.assertIn(self.env["CANDIDATE"] + "\t" + ref, refs)
        self.env["GITHUB_SHA"] = self.env["CANDIDATE"]
        self.command(*self.prepare, cwd=self.build)
        self.command(*self.push, cwd=self.build)
        self.command("git", "checkout", "--detach", "HEAD^", cwd=self.build)
        self.env["GITHUB_SHA"] = self.command("git", "rev-parse", "HEAD", cwd=self.build)
        self.command(*self.prepare, cwd=self.build, ok=False)
        self.command(*self.push, cwd=self.build, ok=False)
        self.assertEqual(self.command("git", "ls-remote", "origin"), refs)

    def test_branch_advance_does_not_leave_a_tag(self):
        self.command("git", "checkout", "--detach", self.env["GITHUB_SHA"])
        self.commit("concurrent change")
        self.command("git", "push", "origin", "HEAD:refs/heads/main")
        advanced = self.command("git", "ls-remote", "origin")
        self.command(*self.push, cwd=self.build, ok=False)
        self.assertEqual(self.command("git", "ls-remote", "origin"), advanced)


if __name__ == "__main__":
    unittest.main()
