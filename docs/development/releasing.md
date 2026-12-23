# Releasing

How to cut a new jsonatapy/jsonata-core release.

## Before dispatching

1. **Keep `CHANGELOG.md`'s `[Unreleased]` section current as you go**, not just at release
   time — add an entry under `### Added`/`### Changed`/`### Fixed`/etc. as part of the PR that
   introduces the change, the same way you'd update tests. The release workflow enforces this: it
   refuses to release if `[Unreleased]` has no entries, but a changelog written
   after-the-fact from a commit-message dump is much lower quality than one written when the
   change was still fresh in your head.
2. Choose a version. The major and minor numbers track the upstream jsonata-js line.
   Patch numbers are independent. The workflow accepts the current version for retries
   or a single patch, minor or major increment with lower components reset.
3. Check that **Test Suite**, **Code Quality** and **Security Scanning** passed on
   the exact branch commit. In the latest push or manual run of each workflow, the
   gate job (**All Tests Passed**, **Lint Summary**, **Security Summary**) must have
   succeeded. Missing, cancelled and pending results block release.

## Rehearse and publish

Use [Release](https://github.com/txjmb/jsonata-core/blob/main/.github/workflows/release.yml) in Actions or run the following
commands from the repository. Replace `X.Y.Z` with the intended version.

```bash
gh workflow run release.yml --ref main -f version=X.Y.Z -f dry_run=true
```

A rehearsal prepares a local version commit and runs the release checks. It leaves
the remote branch, tags, registries and GitHub Releases unchanged. Inspect the
dry-run summary and changelog preview. To publish, start a new run on the same
revision with the same inputs and dry run disabled.

```bash
gh workflow run release.yml --ref main -f version=X.Y.Z -f dry_run=false
```

The optional `release_name` appears in the changelog and GitHub Release title.

## What the workflow verifies

1. The preparation job updates the manifests, lockfiles, README and changelog locally.
   It shares the new commit as a Git bundle. Each consumer verifies its SHA. An
   existing tag must point to the dispatched commit and have release notes.
2. Both modes build wheels, the Python source distribution and CLI binaries, test the
   wheels, generate the release notes and verify the packaged crate with `cargo package`.
   A failed prerequisite stops the release before any push or publication.
3. A real run pushes the commit and annotated tag together. If the branch advanced
   during the build, the push fails without creating the tag. Both registries wait
   for this step. The GitHub Release requires both publishers to succeed.

All release builds, wheel tests and backfills use GitHub-hosted runners by
default. Hosted macOS ARM64 runners are sometimes too scarce to pick up a job
before GitHub gives up on it, which cancels the macOS builds and stops the
release before anything is pushed. When that happens, dispatch again (or
dispatch `release-macos-backfill.yml`) with `macos_runner: self-hosted`. The
macOS wheels, CLI binary and wheel tests then run on the self-hosted Mac Mini
(`self-hosted, macOS, ARM64`), and the run waits for it when it is busy or
offline.

On the Mac Mini those jobs get the workflow's read-only token, no secrets and
no stored Git credentials, and the publish steps stay on hosted Linux. The Mac
does upload the macOS wheels and CLI binary that those steps publish, and it
also runs PR benchmark builds. So each of those jobs installs pinned,
checksummed rustup and uv, and keeps Rust, rustup, uv and its Pythons in fresh
directories under `RUNNER_TEMP` instead of the home directory
(`.github/actions/fresh-mac-toolchains`; bump its versions and checksums
together). The jobs still run as the runner's user on a machine that PR code
has run on, so the hosted default remains the cleaner build environment.

## Recover a partial release

Use **Re-run failed jobs** on the original workflow run while its artifacts are
available. This keeps the original candidate and CI evidence. Registry uploads
that already succeeded can be skipped.

For a new dispatch, check that the branch still points to the tagged release commit.
GitHub normally skips push workflows for commits pushed with `GITHUB_TOKEN`. If
the bump has no checks, run `test.yml`, `lint.yml` and `security.yml` manually on
that branch, wait for success, then dispatch the same version. If the tag points
elsewhere, stop and reconcile the release history. Never move a published tag.

## After publication

- The Mac Mini measures release performance with read-only repository access.
  A GitHub-hosted job downloads its JSON results, saves the baseline under
  `results/macos-arm64/` on `benchmark-data`, updates the performance page and
  README chart on `main`, and opens an issue for regressions above 10%.
  - This runner needs Node.js manually provisioned once (`scripts/setup-macos-benchmark-runner.sh`,
    run directly on the runner host, not in CI) — everything else (Python via `uv`, the Rust
    toolchain) is installed fresh by the workflow's own GitHub Actions on every run. See that
    script's comments for why (sudo/Homebrew weren't available, so it installs Node as a
    plain user-space binary and extends the runner's own `.path` file instead).
  - A separate, PR/push-triggered workflow (`.github/workflows/benchmark.yml`) runs on
    `ubuntu-latest` and maintains its **own**, separate baseline under `results/ubuntu-latest/` —
    intentionally decoupled from this job's macOS baseline, since comparing a `ubuntu-latest` PR
    run against a Mac Mini release baseline would be exactly the apples-to-oranges mismatch this
    setup exists to avoid.

## Verify the published release

- Verify the new version on PyPI/crates.io and that `import jsonatapy;
  print(jsonatapy.__version__)` reports the expected version.
- If anything about the release process itself needs fixing, that's a `.github/workflows/release.yml`
  change like any other — it's not a separate, undocumented process.
