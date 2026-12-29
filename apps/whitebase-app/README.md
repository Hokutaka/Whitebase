# Whitebase App

日本語 · [English](README.en.md)

配列の加算、合計、浮動小数点の加算について、計算結果と処理時間を比べる画面です。起動時に選んだ経路が `ROUTE` に表示されます。デスクトップ版は Tauri IPC、ブラウザ版は Whitebase Server に接続できると HTTP、接続できないと WebAssembly を使います。

## ブラウザで試す

Windows では Node.js 24 と Rust を用意し、リポジトリのルートで次を実行します。[開発手順](../../CONTRIBUTING.md)と[経路の説明](../../docs/Overview.ja.md)も参照できます。

```powershell
scripts\ops.bat setup
scripts\ops.bat web-dev
```

1. Whitebase Server を起動せずに、開発サーバーが表示した URL を開きます。`ROUTE` が `WebAssembly` になったことを確認します。
2. `Array add` と `f32` を選び、`RUN BENCHMARK` を押します。`Running` の間に次の演算を選べます。結果欄の `Warmup / Iterations` には、実行を開始したときの予備実行回数と計測回数が出ます。
3. `Sum f64` で要素数を 10,000,000、予備実行を 0 回、計測を 101 回にすると、合計の上限を超えて `Failed` になります。前回の最速値と比較表が消え、エラーが表示されます。要素数を 65,536、計測を 4 回に変更して再実行すると、結果欄に `0 / 4` が表示されます。

## 計測と画面の応答を確認する

ブラウザの WebAssembly 計測では、[Web Worker](src/benchmark.worker.ts) が毎回 WASM を初期化し、選んだ演算を実行します。[画面側](src/benchmark.ts)は、結果またはエラーを受け取ると Worker を終了します。表に出る時間は Runner が計測した演算の時間です。ボタンを押してから結果を見るまでには、Worker の起動と初期化の時間もかかります。

Node.js 24 以上で、リポジトリのルートから `npm --prefix apps/whitebase-app test` を実行できます。[試験](tests/benchmark.test.mjs)は Worker の応答を模擬し、要求内容、エラーからの再実行、終了処理を検査します。[再実行の試験](tests/report.test.mjs)では、再実行した側だけ結果が更新されることと、実行中の重複送信を防げることを確認します。
