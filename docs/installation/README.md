# Installation status

There are no installable Veyra releases or system-network components. The
workspace's current CLI is a development tool, not a VPN or proxy.

With the pinned Rust toolchain, `cargo run --locked -p veyra` prints status.
`cargo run --locked -p veyra -- --check-profile PATH` performs a limited,
read-only syntax check as described in the README. It does not install cores,
connect, store credentials, alter routes, or verify protection. No package,
installer, Dioxus desktop application, driver or uninstall procedure exists yet.
