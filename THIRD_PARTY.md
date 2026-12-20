# Third-party attribution and dependencies

Veyra is an independent Rust project informed by the public behavior and
architecture of [WayOut](https://github.com/justVisiting992/WayOut), AGPL-3.0,
revision `05c42a86c4c2b9dfb953c0f1362aa1511c222e24b8e22598eb354a88c71b9ea6`.
No WayOut application source files or binaries are copied into this workspace.
The AGPL license text is the standard license text from that repository. The
reference constants and scenario concepts are acknowledged in the investigation.

There are currently no external Cargo dependencies and no bundled core binaries,
fonts or third-party assets. The Rust toolchain and standard library have their
own licenses. Future redistribution of Aether, Xray, Dioxus, fonts or other
components requires version- and target-specific verification, notices and
license texts before distribution; reference notices for Android are not a
substitute for a desktop dependency inventory.

See the [preliminary license audit](docs/security/THIRD_PARTY_LICENSE_AUDIT.md)
and [source research](docs/research/REFERENCE_IMPLEMENTATIONS.md). Neither is a
legal approval to distribute any candidate component.
