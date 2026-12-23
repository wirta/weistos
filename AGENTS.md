# Working on Weistos

Weistos is a Rust 2024 desktop vector editor. Its core interaction is aiming a straight stroke with live feedback, then drawing or carving on release. Keep that loop fast and predictable.

## Start with the task

1. Check `git status -sb`. Keep unrelated edits intact. Read [README.md](README.md) for user-facing behavior.
2. Use the table below to jump to the symbols for your change. [Architecture](docs/architecture.md) covers state, event flow, geometry, and failure cases. Read the relevant section and its tests first.
3. Follow callers before changing a shared method. When SIECode is available, use `find` for behavior and `impact` for shared symbols. Otherwise search for the symbol names directly.

| Change | Entry points |
| --- | --- |
| Mouse, keys, zoom, snap | `Studio::pointer`, `keys`, `canvas` in src/main.rs |
| Tools and previews | `Tool`, `Action`, `Drag`, `Studio::apply`, `finish` |
| Colors, layers, layout, icons | `Studio::workspace`, `tools`, `panel`, `top`, `status`, `glyph` in src/interface.rs |
| Project and canvas dialogs | `Studio::update`, `open`, `save` in src/main.rs |
| Selection and clipboard | `Studio::copy`, `delete`, `paste`, `moved`, `Layer::copy`, `transform` |
| Drawing, erasing, fill boundaries | `line`, `Layer::paint`, `Art::enclosed`, `shade` in src/art.rs |
| Persistence, export | `Studio::open`, `save`, `Art::valid`, `raster`, `svg` |
| Regression tests | src/tests.rs, including headless egui input tests |

## Keep changes focused

- Keep document and geometry code independent of egui. Keep event handling, dialogs and transient view state in the UI. Extract cohesive helpers when adding behavior to large methods.
- Use one implementation for preview and commit. Preserve one undo step per completed edit. Avoid copying geometry in the pointer loop when it can stay shared.
- Preserve older project files. Give new fields compatible defaults or an explicit migration. Test opening old data and round-tripping new data.
- Prefer existing crates. Explain new dependencies and commit intentional lockfile updates. Keep generated builds, local agent state, private drawings and credentials out of Git.
- Before publishing, verify author, committer and tagger use GitHub no-reply addresses. Scan history and release contents for secrets. Distribute only the ZIP produced by the packaging script. Ordinary Cargo builds can embed personal paths.
- Add a focused regression test for behavior changes. Update README for controls and the architecture guide for changed invariants or symbol locations. Keep these notes current instead of appending work logs.

## Verify from the repository root

Use stable Rust with rustfmt and Clippy. On Windows use the MSVC toolchain and C++ build tools.

```sh
cargo fmt --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
cargo build --locked --release
git diff --check
git diff --cached --check
```

For UI work, also run the app and check the affected gestures, focus, layout and cancellation. Review the actual diff and staged file list. Report any checks that could not run. For a requested release follow [the release checklist](docs/releasing.md).
