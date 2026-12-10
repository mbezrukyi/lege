check:
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test

corpus:
    cargo run --release --package session --example corpus
