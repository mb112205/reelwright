# Reelwright

Reelwright is a free, open-source video editor and compositor for anyone with a creative idea, built to be powerful enough for professionals. It combines editing, color grading, effects, motion graphics, 2D animation and audio in one app, and an AI operator can drive every tool through MCP.

> **Status:** M0 (setup and risk experiments). Nothing is usable yet.

## Plan

- Architecture: https://claude.ai/artifact/7NNRJ1HjwMupny9RagVwwX
- Milestone 1 spec: https://claude.ai/artifact/Sdw5dTCR2QXQpWftwATcRZ
- Decisions: [`docs/decisions/`](docs/decisions/)
- Requirements with IDs: [`docs/requirements/`](docs/requirements/)

Platforms: macOS (Apple Silicon) first, then Linux, then Windows.

## Building

Requirements on macOS:

- Xcode Command Line Tools
- Rust (via rustup); the toolchain version is pinned in `rust-toolchain.toml`

```bash
cargo build --workspace
cargo test --workspace
```

## License

- The application is licensed under GPL-3.0-or-later (see `LICENSE`).
- The plugin SDK in `sdk/` is licensed under MIT (see `sdk/LICENSE`), so plugins of any license can build on it.

## Contributing

Contributions are welcome under the Developer Certificate of Origin: sign off every commit with `git commit -s`. See [`CONTRIBUTING.md`](CONTRIBUTING.md).
