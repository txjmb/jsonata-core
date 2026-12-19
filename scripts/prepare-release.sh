#!/usr/bin/env bash
# Prepare a local commit on the dispatched revision. This step has read-only
# repository access for both rehearsals and real releases.
set -euo pipefail
version=${1:?expected a release version}
tag="refs/tags/v$version"
test "$(git rev-parse HEAD)" = "$GITHUB_SHA"
./scripts/check-release-version.sh "$version"

if git show-ref --verify --quiet "$tag"; then
    # Never regenerate locks or the changelog when resuming the exact tag.
    if [[ "$(git rev-parse "$tag^{commit}")" != "$GITHUB_SHA" ]]; then
        echo "::error::$tag already exists at a different commit." >&2
        exit 1
    fi
    grep -Fxq "version = \"$version\"" Cargo.toml
    ./scripts/release-notes.sh "$version" >/dev/null
else
    sed -i "s/^version = \".*\"/version = \"$version\"/" Cargo.toml pyproject.toml
    cargo update -p jsonata-core
    uv lock
    sed -i -E \
        -e "s/^(jsonata-core = \")[0-9]+\.[0-9]+\.[0-9]+(\")/\1$version\2/" \
        -e "s/^(jsonata-core = \{ version = \")[0-9]+\.[0-9]+\.[0-9]+(\")/\1$version\2/" \
        README.md
    if ! grep -Fq "jsonata-core = \"$version\"" README.md; then
        echo "::warning::Check the Cargo install snippet in README.md."
    fi

    # A manually prepared release can already have a named version heading.
    if ! awk -v heading="## [$version]" 'index($0, heading) == 1 { found=1 } END { exit !found }' CHANGELOG.md; then
        ./scripts/bump-changelog.sh "$version"
    fi
    git add Cargo.toml pyproject.toml Cargo.lock uv.lock CHANGELOG.md README.md
    if ! git diff --cached --quiet; then
        git -c user.name='github-actions[bot]' \
            -c user.email='github-actions[bot]@users.noreply.github.com' \
            commit -m "chore: Bump version to $version"
        # Only the new commit and changed objects travel between jobs.
        git bundle create "$RUNNER_TEMP/release.bundle" HEAD "^$GITHUB_SHA"
    fi
fi
echo "sha=$(git rev-parse HEAD)" >> "$GITHUB_OUTPUT"
