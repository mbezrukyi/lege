build_folder := `cargo metadata --format-version 1 --no-deps | sed 's/.*"target_directory":"\([^"]*\)".*/\1/'`
build_folder_of_the_commit := build_folder + "/compare"
scenarios := "cargo run --quiet --release --package lege --example scenarios --"

check:
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace

corpus:
    cargo run --release --package corpus

measure:
    cargo build --release --package lege
    {{scenarios}} measure {{build_folder}}/release/lege

compare commit=`git merge-base HEAD master`:
    #!/usr/bin/env bash
    set -euo pipefail
    if ! git cat-file -e {{commit}}:crates/lege/Cargo.toml 2>/dev/null; then
        echo "the commit {{commit}} holds no lege to build; name a later one: just compare <commit>" >&2
        exit 1
    fi
    aside=$(mktemp -d)
    trap 'git worktree remove --force "$aside/code" 2>/dev/null; rm -rf "$aside"' EXIT
    git worktree add --quiet --detach "$aside/code" {{commit}}
    (cd "$aside/code" && CARGO_TARGET_DIR={{build_folder_of_the_commit}} cargo build --release --package lege)
    cp {{build_folder_of_the_commit}}/release/lege "$aside/lege-of-the-commit"
    cargo build --release --package lege
    cp {{build_folder}}/release/lege "$aside/lege-of-the-current-code"
    {{scenarios}} compare "$aside/lege-of-the-commit" "$aside/lege-of-the-current-code"

profile kind scenario book="typical":
    cargo build --profile profiling --package lege
    {{scenarios}} profile {{kind}} {{scenario}} {{book}} {{build_folder}}/profiling/lege
