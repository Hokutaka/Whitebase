# 同じ画素列を CPU・SIMD・GPU で計算する

[English](Cerune-Columns.en.md) · [Cerune の関数](../../crates/backend/integration/contrast.ceru) · [計測用プログラム](../../crates/compute/whitebase-runner/examples/cerune_columns.rs) · [1回ずつ呼ぶ加算の比較](Cerune-Integration.md)

`contrast(pixel, average)` は画素の値から近くの画素の平均を引く関数です。入力に2本の整数列を渡すと、同じ位置にある値を引いた結果が順に返ります。

```text
画素     64   160    14   255     0
平均     64   128   128   128   255
差        0    32  -114   127  -255
          ↑ 周囲より明るい画素は正、暗い画素は負
```

## 試す

[開発環境](../../CONTRIBUTING.md)を用意し、Windows か Linux の x86-64 で実行します。Windows と Linux の CI でも最初のコマンドを使います。

```sh
cargo run --locked -p whitebase-runner --example cerune_columns -- --check
cargo run --locked -p whitebase-runner --release --example cerune_columns
cargo run --locked -p whitebase-runner --release --features cerune-gpu --example cerune_columns -- vulkan hardware
```

- `--check` で67個の差を Rust の期待値と照合します。位置 3・4・64・66 で同時に桁あふれを起こしたときは、最初に失敗した位置が3、合計が4で、理由・命令番号・NodeId・ソース位置が元の SSA と一致すると合格です。元の SSA と、Cerune が提供する各変換を1個ずつ適用した SSA で試します。
- 2行目で CPU の1スレッドと4スレッド、SSE2 で4画素ずつ処理する SIMD を測ります。SIMD も1スレッドです。
- 3行目で機器の準備を毎回行う GPU と、同じ機器・シェーダーを再利用する GPU を加えます。API は `vulkan`・`dx12`・`metal`、機器は `hardware`・`software` から環境に合う組を明示します。要求した機器が使えない場合はエラーで終了します。

## 保存した関数でも確かめる

[Cargo.toml](../../Cargo.toml) で指定した [Cerune 開発版 685fd214](https://github.com/Cerune-Lang/Cerune/tree/685fd2142fd2f789bbb4f3a11b899f9365792915) では、`i32` の引き算を保存できます。`--check` と計測前の検査では、`contrast.ceru` を一度読み、同じプログラムから画素列を計算する関数と[保存した関数](../../crates/compute/whitebase-runner/examples/saved/mod.rs)を用意します。

1. IR と VM の保存データをメモリから読み戻します。IR は HIR・MIR・SSA と SSA に変換を1個ずつ施した4通り、VM は保存した命令で実行します。8通りで引数2個と戻り値の型が `i32`、呼出し深さの上限が1であることを確かめます。
2. 同じ関数に1画素ずつ、正常な67組、桁あふれを含む67組、元の67組の順に渡します。位置3・64では `i32::MIN - 1`、位置4・66では `i32::MAX - (-1)` を試します。各呼出しは独立しているため、失敗した次の画素も検査できます。
3. 値は Rust の `checked_sub`、停止理由・式の番号・ファイル番号・ソース位置は変換前の SSA による CPU 計算と照合します。成功時も停止時も関数の標準出力は空です。

この1,608回の呼出しを終えてから保存版の関数を解放し、次の計測に入ります。

## 時間の読み方

元の SSA から関数を用意し、位置 `i` で画素を `(71*i+11)%256`、平均値を `(43*i+59)%256` とした65,539組を渡します。毎回先頭の経路を入れ替え、Runner の既定値で3回の準備運転後に10回計測します。各回の終了時に全出力を照合します。

標準出力には1計測につき JSON が1行出ます。確認の進捗は標準エラー出力に出ます。

| 項目 | 記録する時間 |
| --- | --- |
| `call_ns` | 入力の検査から結果と記録の取得まで。初回のソースのコンパイルと Rust の期待値との照合は計測の前後に実施 |
| `stage_ns` | CPU・SIMD の配列計算。GPU は命令の準備・送信と完了待ちを含むホスト側の時間 |
| `setup_ns` / `prepared_setup_ns` | 呼出しごとの機器の準備時間 / 使い回す機器の初期費用。後者は全体で1回だけ加算 |
| `pack_ns` / `upload_ns` / `read_ns` | GPU 用に入力を並べる時間 / GPU への転送 / 結果の読取り |

## 実測

[Cerune 0029f89c](https://github.com/Cerune-Lang/Cerune/commit/0029f89c05de0eb5959417d091d431cffaa27f9c)、Ryzen 9 5950X、RTX 3070、Windows x64、Rust 1.98.0 の Release 版で測りました。各列は各 API を選んだ1回の起動です。数値は `call_ns` の中央値をミリ秒に直した値です。

| Windows x64 | DX12 | Vulkan |
| --- | ---: | ---: |
| CPU × 1 | 46.36 | 44.43 |
| CPU × 4 | 22.11 | 13.87 |
| SIMD | 3.21 | 3.24 |
| GPU | 114.25 | 111.84 |
| GPU (`prepared-gpu`) | 7.13 | 6.95 |

準備済みの機器を使う場合、最初に DX12 で 376.79 ms、Vulkan で 73.43 ms かかりました。1回限りの計算にはこの時間も影響します。Linux x64（WSL、Rust 1.97.1）では CPU × 1 が 30.03 ms、CPU × 4 が 9.07 ms、SIMD が 2.59 ms でした。この引き算では、演算の前後に画素を転送する費用が大きく、SIMD が最短でした。
