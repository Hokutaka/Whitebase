# Whitebase Control Center

[日本語](Whitebase%20Control%20Center.md)

![Whitebase Control Center](../images/whitebase-control-center.png)

Run Cargo checks, formatting, Clippy, tests and builds from a native Windows or Linux window. The controls also start and stop Whitebase Server. The log shows command output, exit status and elapsed time.

During Check All, Build All or Release All, Stop cancels the queued tasks and asks the command launched directly by Control Center to stop. Tools and servers launched by that command can keep running. The log shows the number of tasks skipped and any exit result observed before termination.

## Run from the repository root

```sh
cargo run --locked -p whitebase-control-center
```

Use `cargo build --release --locked -p whitebase-control-center` for an optimized executable in `target/release/`. Its name is `whitebase-control-center.exe` on Windows and `whitebase-control-center` on Linux.

## Check Japanese text

Control Center asks the operating system for Japanese glyphs for labels and monospaced logs. Install a font with Japanese coverage if you see squares, then restart the app. The Ubuntu CI job uses `fonts-droid-fallback`.

The following check builds both styles in memory and verifies that each character has a glyph in the font atlas. It runs without a window or GPU.

```sh
cargo test --locked -p whitebase-control-center -- --ignored --exact tests::japanese_glyphs_render_in_labels_and_logs
```

Cargo tasks run directly. On Windows, selected native build commands call `scripts/ops.bat`. See [Whitebase Operations](Whitebase%20Operations.md) and [Whitebase Control Panel](Whitebase%20Control%20Panel.md) (Japanese).
