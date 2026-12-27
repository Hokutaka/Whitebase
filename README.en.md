[![CI](https://github.com/Hokutaka/Whitebase/actions/workflows/main.yml/badge.svg?branch=main)](https://github.com/Hokutaka/Whitebase/actions/workflows/main.yml)
[![CodeQL](https://github.com/Hokutaka/Whitebase/actions/workflows/github-code-scanning/codeql/badge.svg?branch=main)](https://github.com/Hokutaka/Whitebase/actions/workflows/github-code-scanning/codeql)

[日本語](README.md) | **English**

# Whitebase

Whitebase is an experimental repository for comparing the results and timing of computations in Rust, C++, Assembly and Cerune.

The addition example uses Whitebase Core to call each implementation. Runner records the timing and checks the result, including the sign of zero. The pixel example calls Cerune’s compute API directly to check failure positions and measure GPU transfer time. Projects that use these computations develop their applications independently.

This is an experimental project. Use it at your own risk.

## Documentation

- [Cerune call paths and measured results](docs/Layer/Cerune-Integration.en.md)
- [Processing and timing pixel batches on CPU, SIMD and GPU](docs/Layer/Cerune-Columns.en.md)
- [Detailed documentation](/docs/Overview.en.md)
- [Project structure](docs/project-tree.md)
- [Layer Overview (Japanese)](docs/Layer/Layer-Overview.md)

### Operation Tools

| Name | Implementation |
| --- | --- |
| [Whitebase Operations](docs/tools/Whitebase%20Operations.md) | Windows Batch / Linux Native Shell |
| [Whitebase Control Center](docs/tools/Whitebase%20Control%20Center.en.md) | Rust + egui / Windows and Linux |
| [Whitebase Control Panel](docs/tools/Whitebase%20Control%20Panel.md) | C# + WPF / Windows |

## License

MIT License