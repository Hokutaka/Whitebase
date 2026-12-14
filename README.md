[![CI](https://github.com/Hokutaka/Whitebase/actions/workflows/main.yml/badge.svg?branch=main)](https://github.com/Hokutaka/Whitebase/actions/workflows/main.yml)
[![CodeQL](https://github.com/Hokutaka/Whitebase/actions/workflows/github-code-scanning/codeql/badge.svg?branch=main)](https://github.com/Hokutaka/Whitebase/actions/workflows/github-code-scanning/codeql)

**日本語** | [English](README.en.md)

# Whitebase

Whitebase は、同じ計算を Rust、C++、Assembly、Cerune で実行し、値や処理時間を比べるための実験用リポジトリです。

例えば Whitebase Core から加算を呼び出し、Runner で戻り値と時間を記録できます。浮動小数点の加算ではゼロの符号まで調べます。画素列の例では Cerune の計算機能を直接呼び、誤りが起きた位置や GPU への転送時間を記録します。用途ごとのアプリケーションは各プロジェクトで開発しています。

実験用プロジェクトのため、利用は自己責任でお願いします。

## Documentation

- [Cerune の経路別の呼出し方と実測結果](docs/Layer/Cerune-Integration.md)
- [画素列を CPU・SIMD・GPU で処理する例と計測方法](docs/Layer/Cerune-Columns.md)
- [詳しい説明](/docs/Overview.ja.md)
- [プロジェクト構成](docs/project-tree.md)
- [レイヤーの説明](docs/Layer/Layer-Overview.md)

### Tools

| 名称 | 実装内容 |
| --- | --- |
| [Whitebase Operations](docs/tools/Whitebase%20Operations.md) | Windows Batch / Linux Native Shell |
| [Whitebase Control Center](docs/tools/Whitebase%20Control%20Center.md) | Rust + egui / Windows and Linux |
| [Whitebase Control Panel](docs/tools/Whitebase%20Control%20Panel.md) | C# + WPF / Windows |

## License

MIT LICENSE