#!/bin/sh
# Usage: ./publish.sh [--dry-run] version [rust|js|python|go]...
#
#   ./publish.sh 7.0.0-rc1              every language, one after the other
#   ./publish.sh 7.0.0-rc1 js python    only these
#
# Publishes a version that GitHub has built and tested. GitHub cannot publish anything
# itself, so that nobody can do it with only a change to a repository. Somebody has to
# run this. (In Go a tag publishes, so a rule on GitHub protects the tags of dtl-go.)
#
# This runs the usual commands of each registry, and shows each one. It has no passwords
# or tokens, and reads none: the commands ask for them as they always do. It asks before
# it publishes, and there is no option to leave the question out.
#
# With --dry-run it does all the checks, and only shows the commands that publish.
#
# It needs the dtl-js, dtl-py and dtl-go repositories next to this one, with the tags,
# and the tools gh, shasum, cargo, npm and twine.
set -e

root=$(cd "$(dirname "$0")/.." && pwd)
core=$(cd "$(dirname "$0")" && pwd)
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

need() {
    command -v "$1" > /dev/null || fail "this needs the command $1"
}

# Usage: confirm question
confirm() {
    if [ -n "$dry_run" ]; then return 0; fi
    printf '\n%s [y/N] ' "$1"
    read -r answer
    case "$answer" in
        y | Y | yes) return 0 ;;
        *) echo "Left out." && return 1 ;;
    esac
}

# Usage: check_source folder file pattern
#
# Checks that the tag is the same commit here and on GitHub, and that the source has
# this version there. The pattern finds the version in the file. Without the first check,
# somebody who moves the tag on GitHub could have another source published.
check_source() {
    [ -d "$1/.git" ] || fail "there is no repository in $1"
    commit=$(git -C "$1" rev-parse --verify --quiet "refs/tags/$tag^{commit}") ||
        fail "$1 has no tag $tag"
    # If the tag has a message, the last line is the commit, and the one before is the tag.
    on_github=$(git -C "$1" ls-remote origin "refs/tags/$tag" "refs/tags/$tag^{}" |
        tail -n 1 | cut -f 1)
    [ "$commit" = "$on_github" ] ||
        fail "the tag $tag in $1 is $commit, and on GitHub it is ${on_github:-not there}"

    found=$(git -C "$1" show "$commit:$2" | sed -n "s/$3/\1/p" | head -n 1)
    [ "$found" = "$version" ] || fail "$2 in $1 has version $found, and not $version"
}

# Usage: check_pinned folder manifest
#
# Checks that the lock file at the tag has the exact version of all Rust packages.
# Otherwise a build takes the newest ones, and nobody has seen those. check_source comes
# first.
check_pinned() {
    package="$work/pinned/$(basename "$1")"
    git clone --quiet --branch "$tag" "$1" "$package" 2> /dev/null
    # The build uses the source of DTL from its tag, and so does the lock file.
    dtl=$(sed -n 's/^dtl = .*version = "\([^"]*\)".*/\1/p' "$package/$2")
    git clone --quiet --branch "v$dtl" "$core" "$package-dtl" 2> /dev/null ||
        fail "$core has no tag v$dtl, which $1 needs"
    # With --locked, cargo stops if it would have to choose a version itself.
    cargo metadata --locked --format-version 1 --manifest-path "$package/$2" \
        --config "patch.crates-io.dtl-rs.path='$package-dtl/crates/dtl'" > /dev/null ||
        fail "the dependencies of $1 are not pinned. See its docs/development.md"
}

# Usage: get_release repository
#
# Gets the files that GitHub built into $files, and shows them. check_source comes first.
get_release() {
    files="$work/$1"
    gh release download "$tag" --repo "ionzero/$1" --dir "$files" ||
        fail "ionzero/$1 has no release $tag. Is its Release workflow ready?"
    (cd "$files" && shasum -a 256 --check SHA256SUMS > /dev/null) ||
        fail "the files of ionzero/$1 are damaged"
    # A draft can be older than the tag, if the tag was moved and the new build failed.
    built=$(cat "$files/COMMIT")
    [ "$built" = "$commit" ] ||
        fail "the files of ionzero/$1 are from $built, and the tag $tag is $commit"

    echo "Built by GitHub from $commit:"
    cat "$files/SHA256SUMS"
}

# Usage: show_release repository
#
# Changes the draft on the Releases page into a release that everybody can see.
show_release() {
    run gh release edit "$tag" --repo "ionzero/$1" --draft=false
}

publish_rust() {
    need cargo
    check_source "$core" crates/dtl/Cargo.toml '^version = "\(.*\)"'
    # A copy of the tag, so that other changes in this folder do not matter.
    git clone --quiet --branch "$tag" "$core" "$work/source" 2> /dev/null
    "$work/source/check-version.sh" "$tag"
    get_release dtl
    confirm "Put the Rust packages on crates.io, and show the release of dtl?" || return 0
    cd "$work/source"
    # libdtl is not for Rust programs. It is on the Releases page.
    run cargo publish --locked --workspace --exclude dtl-c
    cd "$core"
    show_release dtl
}

publish_js() {
    need npm
    need cargo
    check_source "$root/dtl-js" package.json '^ *"version": "\(.*\)".*'
    check_pinned "$root/dtl-js" core/Cargo.toml
    get_release dtl-js
    # Everyone gets "latest" without asking for it, so an unfinished version is "next".
    case "$version" in
        *-*) npm_tag=next ;;
        *) npm_tag=latest ;;
    esac
    confirm "Put dtl-js on npm as \"$npm_tag\", and show its release?" || return 0
    run npm publish "$files/dtl-js-$version.tgz" --tag "$npm_tag"
    show_release dtl-js
}

publish_python() {
    need twine
    need cargo
    check_source "$root/dtl-py" Cargo.toml '^version = "\(.*\)"'
    check_pinned "$root/dtl-py" Cargo.toml
    get_release dtl-py
    confirm "Put dtl-py on PyPI, and show its release?" || return 0
    run twine upload "$files"/*.whl
    show_release dtl-py
}

# Go has no registry: a version is a tag. The libraries have to be in the repository
# before that, and its workflow gets them from the release of dtl.
publish_go() {
    go="$root/dtl-go"
    [ -d "$go/.git" ] || fail "there is no repository in $go"
    git -C "$go" fetch --quiet origin master
    commit=$(git -C "$go" rev-parse FETCH_HEAD)
    found=$(git -C "$go" show "$commit:dtl.h" |
        sed -n 's/^#define DTL_VERSION "\(.*\)"/\1/p')

    if [ "$found" != "$version" ]; then
        echo "The master branch of dtl-go has DTL $found, and not $version."
        confirm "Start the workflow that makes a pull request with $version?" || return 0
        run gh workflow run update.yml --repo ionzero/dtl-go --field "version=$version"
        echo "Examine and merge the pull request. Then run: ./publish.sh $version go"
        return 0
    fi

    git --no-pager -C "$go" log -1 --format='The master branch of dtl-go is %h, %s (%an, %ad)' "$commit"
    confirm "Tag this commit as $tag?" || return 0
    run git -C "$go" tag "$tag" "$commit"
    run git -C "$go" push origin "$tag"
}

dry_run=
if [ "$1" = --dry-run ]; then
    dry_run=yes
    shift
fi
version=${1#v}
case "$version" in
    [0-9]*.[0-9]*.[0-9]*) shift ;;
    *) fail "usage: ./publish.sh [--dry-run] version [rust|js|python|go]..." ;;
esac
tag="v$version"
# The order matters: the workflow of Go needs the release of dtl.
[ $# -gt 0 ] || set -- rust js python go
for language in "$@"; do
    case "$language" in
        rust | js | python | go) ;;
        *) fail "there is no language $language, only rust, js, python and go" ;;
    esac
done

need git
need gh
need shasum
# The questions are for a person, and not for another program.
[ -n "$dry_run" ] || [ -t 0 ] || fail "run this in a terminal"

for language in "$@"; do
    printf '\n== %s ==\n' "$language"
    "publish_$language"
done
