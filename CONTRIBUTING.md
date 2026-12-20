# Contributing

Use the stable toolchain pinned in `rust-toolchain.toml`. Run:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --workspace --locked
```

Do not claim network safety from pure tests. Document platform, test scope and
failure modes. Avoid secrets in fixtures and logs; never add unchecked core
binaries. All contributions are under AGPL-3.0-only. Keep UI, engine, platform
privilege, and pure decisions separated. See the status and threat documents.
