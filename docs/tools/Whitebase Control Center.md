# Whitebase Control Center

[English](Whitebase%20Control%20Center.en.md)

![Whitebase Control Center](../images/whitebase-control-center.png)

`Whitebase Control Center`は、開発・検証用のCargoタスクをGUIから実行するための、Windows / Linux対応Rustネイティブアプリケーションです。

ワークスペースのチェック、フォーマット確認、Clippy、テスト、ビルド、Whitebase Serverの起動・停止などを実行できます。
標準出力、実行状態、処理時間は画面上で確認できます。

Check All、Build All、Release All の途中で Stop を押すと、待機中の作業を取り消し、Control Center が直接起動したコマンドに停止を要求します。そのコマンドから起動したビルドツールやサーバーは動き続ける場合があります。ログには省略した作業数と、停止前に確認できた終了結果が残ります。

## リポジトリのルートで起動する

```sh
cargo run --locked -p whitebase-control-center
```

配布用のビルドには `cargo build --release --locked -p whitebase-control-center` を使います。`target/release/` に Windows では `whitebase-control-center.exe`、Linux では `whitebase-control-center` ができます。

## 日本語の表示を確かめる

ボタンの文字と等幅のログに日本語を表示するときは、OS に入っているフォントから必要な字形を探します。文字が四角く表示されるときは、日本語を含むフォントを追加してアプリを起動し直してください。Ubuntu の CI では `fonts-droid-fallback` を使います。

次の試験ではウィンドウを開かずに、両方の書体で「日本語のテスト」を組みます。各文字の字形と、その字形を描いた画像上の領域を確認します。

```sh
cargo test --locked -p whitebase-control-center -- --ignored --exact tests::japanese_glyphs_render_in_labels_and_logs
```

Cargo の操作はアプリが直接実行します。Windows で C++ などをビルドするときは `scripts/ops.bat` を使います。各コマンドは [Whitebase Operations](Whitebase%20Operations.md) と [Whitebase Control Panel](Whitebase%20Control%20Panel.md) で確認できます。
