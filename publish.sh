#!/bin/sh
# Usage: ./publish.sh [--dry-run] version
#
# Publishes a version that GitHub has built and tested. GitHub cannot publish anything
# itself, so that nobody can do it with only a change to the repository. Somebody has to
# run this.
#
# This runs the usual commands, and shows each one. It has no passwords or tokens, and
# reads none: the commands ask for them as they always do. It asks before it publishes,
# and there is no option to leave the question out.
#
# With --dry-run it does all the checks, and only shows the commands that publish.
#
# It needs git, gh, shasum and cargo.
set -e
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fail() {
    echo "publish.sh: $*" >&2
    exit 1
}

# Shows a command that changes something for others, and runs it.
run() {
    echo "+ $*"
    if [ -z "$dry_run" ]; then "$@"; fi
}

dry_run=
if [ "$1" = --dry-run ]; then
    dry_run=yes
    shift
fi
version=${1#v}
tag="v$version"
case "$version" in
    [0-9]*.[0-9]*.[0-9]*) ;;
    *) fail "usage: ./publish.sh [--dry-run] version" ;;
esac
# The question is for a person, and not for another program.
[ -n "$dry_run" ] || [ -t 0 ] || fail "run this in a terminal"
for tool in git gh shasum cargo; do
    command -v "$tool" > /dev/null || fail "this needs the command $tool"
done

# The tag must be the same commit here and on GitHub. Otherwise somebody who moves the tag
# there could have another source published.
commit=$(git rev-parse --verify --quiet "refs/tags/$tag^{commit}") ||
    fail "there is no tag $tag here"
# If the tag has a message, the last line is the commit, and the one before is the tag.
on_github=$(git ls-remote origin "refs/tags/$tag" "refs/tags/$tag^{}" |
    tail -n 1 | cut -f 1)
[ "$commit" = "$on_github" ] ||
    fail "the tag $tag is $commit here, and on GitHub it is ${on_github:-not there}"

# The checks use a copy of the tag, so that other changes in this folder do not matter.
git clone --quiet --branch "$tag" . "$work/source" 2> /dev/null
"$work/source/check-version.sh" "$tag" || fail "the source does not have this version"

files="$work/files"
gh release download "$tag" --repo "ionzero/dtl" --dir "$files" ||
    fail "GitHub has no release $tag. Is the Release workflow ready?"
(cd "$files" && shasum -a 256 --check SHA256SUMS > /dev/null) ||
    fail "the files on GitHub are damaged"
# A draft can be older than the tag, if the tag was moved and the new build failed.
built=$(cat "$files/COMMIT")
[ "$built" = "$commit" ] || fail "the files are from $built, and the tag $tag is $commit"
echo "Built by GitHub from $commit:"
cat "$files/SHA256SUMS"

if [ -z "$dry_run" ]; then
    printf '\n%s [y/N] ' "Put DTL $version on crates.io, and show its release?"
    read -r answer
    [ "$answer" = y ] || [ "$answer" = Y ] || fail "nothing is published"
fi

# With --locked, cargo refuses if a dependency is not pinned. libdtl is not for Rust
# programs, so it is only on the Releases page.
(cd "$work/source" && run cargo publish --locked --workspace --exclude dtl-c)
# Changes the draft on the Releases page into a release that everybody can see.
run gh release edit "$tag" --repo ionzero/dtl --draft=false
