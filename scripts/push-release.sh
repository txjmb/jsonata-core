#!/usr/bin/env bash
# Run only after all builds and tests pass. An existing tag is immutable.
set -euo pipefail
version=${1:?expected a release version}
tag="refs/tags/v$version"
if git show-ref --verify --quiet "$tag"; then
    test "$(git rev-parse "$tag^{commit}")" = "$(git rev-parse HEAD)"
    echo "$tag already points at this release."
    exit 0
fi
git -c user.name='github-actions[bot]' \
    -c user.email='github-actions[bot]@users.noreply.github.com' \
    tag -a "v$version" -m "Release v$version"
# If the branch advanced or another run created the tag, update neither ref.
git push --atomic origin "HEAD:$GITHUB_REF" "$tag"
