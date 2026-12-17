build_folder := `cargo metadata --format-version 1 --no-deps | sed 's/.*"target_directory":"\([^"]*\)".*/\1/'`
commit_build_folder := build_folder + "/compare"
scenarios := "cargo run --quiet --release --package scenarios --"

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
    temporary_folder=$(mktemp -d)
    trap 'git worktree remove --force "$temporary_folder/code" 2>/dev/null; rm -rf "$temporary_folder"' EXIT
    git worktree add --quiet --detach "$temporary_folder/code" {{commit}}
    (cd "$temporary_folder/code" && CARGO_TARGET_DIR={{commit_build_folder}} cargo build --release --package lege)
    cp {{commit_build_folder}}/release/lege "$temporary_folder/commit-lege"
    cargo build --release --package lege
    cp {{build_folder}}/release/lege "$temporary_folder/current-code-lege"
    {{scenarios}} compare "$temporary_folder/commit-lege" "$temporary_folder/current-code-lege"

profile kind scenario book="typical":
    cargo build --profile profiling --package lege
    {{scenarios}} profile {{kind}} {{scenario}} {{book}} {{build_folder}}/profiling/lege
