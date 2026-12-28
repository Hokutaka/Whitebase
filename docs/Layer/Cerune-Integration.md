# Cerune の同じ関数を 36 通りで比較する

[English](Cerune-Integration.en.md) · [入力](../../crates/backend/integration/add_scalar_f64.ceru) · [実行例](../../crates/compute/whitebase-runner/examples/cerune_routes.rs)

`add(lhs: f64, rhs: f64)` の計算結果が、どの経路で呼んでも同じになるか確認します。実行器が 4 種類、定数畳み込み・コピー除去・定数伝播・ループ不変式の移動のいずれかを選ぶ SSA が 4 通り、生成したコードを呼ぶ方法が 28 通りです。

```text
add_scalar_f64.ceru
  └─ Cerune HIR
       ├─ HIR / MIR / SSA / SSA + ssa-const-fold-v1 / SSA + ssa-copy-elim-v1 / SSA + ssa-sccp-v1 / SSA + ssa-licm-v1
       ├─ bytecode → VM
       ├─ C / LLVM / QBE → shared library
       ├─ MIR ─┬─ directly ──────────────────────┐
       │       ├─ SSA → MIR ─────────────────────┼─ LIR → default / register reuse → ASM / Native Object
       │       ├─ SSA → ssa-const-fold-v1 → MIR ─┤
       │       ├─ SSA → ssa-copy-elim-v1 → MIR ──┤
       │       ├─ SSA → ssa-sccp-v1 → MIR ───────┤
       │       └─ SSA → ssa-licm-v1 → MIR ───────┘
       └─ WAT library → wasmi
                 ↓
        ComputeBackend::add_scalar_f64(lhs, rhs)
                 ↓
        Runner → compare_add_scalar_f64 / measure_add_scalar_f64
```

## 実行する

[開発環境](../../CONTRIBUTING.md)の準備後、Windows x64 では MSVC と Clang・LLD、Linux x64（GNU）では C/C++ コンパイラと Clang を用意します。Linux では先に `bash scripts/linux-native.sh release` を実行します。Windows でチェックアウトしたファイルを WSL で使う場合も、このスクリプトの改行は LF に揃えます。

QBE 1.3 が PATH にない場合は、`WHITEBASE_QBE` に実行ファイルのパスを指定します。Windows は `amd64_win`、Linux は `amd64_sysv` を使います。複数の Clang がある場合は LLVM 用の `WHITEBASE_LLVM_CLANG` に、生成した LLVM IR を読める版を指定できます。

```sh
cargo run --locked --release -p whitebase-runner --example cerune_routes
```

各経路で 4 組の入力を試し、VM と同じ結果が得られるか 64 ビットすべてを比較します。VM は Rust の加算とも照合します。

計測前に、加算関数をメモリ上で IR Image と VM Image に保存して読み戻します。IR から HIR・MIR・SSA・4 種の SSA 変換、VM から保存済みの命令を実行します。この 8 通りで引数 2 個と戻り値の型がすべて `f64`、呼出し深さの上限が 1 であることを確認し、4 組すべてで結果の 64 ビットと出力が空であることを調べます。読込み後の実行器は既存の 36 通りに含まれます。表の時間は準備済み関数を繰り返し呼んだ時間です。

| 入力 | 期待するビット列 | 確認する点 |
| --- | --- | --- |
| `0.1 + 0.2` | `3fd3333333333334` | 丸めた入力の加算。十進数の 0.3 を直接丸めた値より 1 ULP 大きい |
| `-0.0 + -0.0` | `8000000000000000` | ゼロの符号 |
| `1.0 + -1.0` | `0000000000000000` | 打ち消し合う値 |
| `f64::from_bits(1) + 0.0` | `0000000000000001` | 最小の正の非正規化数 |

## 関数を準備する

[Cargo.toml](../../Cargo.toml) で全アダプターが使う Cerune を[開発版 685fd214](https://github.com/Cerune-Lang/Cerune/tree/685fd2142fd2f789bbb4f3a11b899f9365792915) に固定しています。[Backend Bridge](../../crates/backend/integration/whitebase-backend-bridge/src/cerune.rs) が対応する演算と実行可否を Core に知らせます。

| 呼び方 | 時計を始める前に行う処理 |
| --- | --- |
| HIR・MIR・SSA・VM | `whitebase-cerune-vm-adapter` で `resolve_ir_function` または `resolve_function` を使い、実行する関数を保持する。最適化は選択した経路にだけ適用する |
| C・LLVM・QBE | 呼出し用の名前で関数を公開し、共有ライブラリをビルドしてロードする |
| Linux x64（GNU）の ASM・Native Object | [Cerune のライブラリ生成 API](https://github.com/Cerune-Lang/Cerune/blob/685fd2142fd2f789bbb4f3a11b899f9365792915/docs/design/native-library.ja.md) で `add` を公開する。呼出し規約が `Abi::Direct`、シンボルが `cerune_export_add`、引数2個と戻り値がすべて `f64` であることを確認してリンクする |
| Windows x64 の ASM・Native Object | ASM には `add` にジャンプする入口を付ける。COFF では関数シンボルをホストから呼べる名前にしてリンクする |
| WAT | 同じ関数に `pub` を付けて `emit_library` で `add` だけを公開し、wasmi で引数と戻り値の型を確認する |

WAT と Linux の両経路は[公開用のソース](../../crates/backend/integration/scalar_library.rs)を共有します。宣言の位置は先頭の `pub ` を含めて数えます。Linux のリンクに渡す命令を調べるには `NativeInput::Mir.linux_library()?` でライブラリを作り、`native_program()` を読みます。`export_manifest()` には関数名、型、宣言位置が残ります。

### レジスタ再利用が効いた箇所を確かめる

[命令を選ぶ処理](../../crates/backend/integration/native_input.rs)では、元の MIR、SSA を通した MIR、SSA に最適化を1つずつ適用して戻した4通りの MIR を使います。6通りの入力それぞれで既定版とレジスタ再利用版を作ります。全12設定で ASM と Native Object からそれぞれ共有ライブラリを作ります。表の `register reuse` が再利用版です。

今回の `add` では、Windows と Linux のどの入力でも書込み直後の読込みが2か所減ります。単体試験では `reused_loads()` で件数を確かめ、既定版と出自が一致し、ASM と Object の両方で命令列が変わることを調べます。下の計測値には、共有ライブラリを呼んで結果を受け取る時間も含まれます。

## Runner から使う

- `compare_add_scalar_f64` に参照経路と比較したい経路の一覧を渡します。結果・一致の有無、準備できない経路（Unavailable）、実行失敗（Failed）を各行に記録します。同じ対象を複数指定したときは最初の位置に一度だけ載せます。
- `measure_add_scalar_f64` は選んだ経路、`run_add_scalar_f64_benchmark` は加算に対応する全経路を測ります。`observe_add_scalar_f64` は文字列で渡した十進数の和を基準にして、丸めの差を調べます。
- 実行例は 1 経路でも不足・不一致・失敗・計測不能があれば終了コード 1 を返します。利用できた経路の結果はそのまま読めます。

## PR で確認すること

[Windows と Linux の CI](../../.github/workflows/main.yml) は両方とも、上の実行例をデバッグビルドで動かします。各経路が揃い、4 組すべてのビット列が一致し、指定順に全経路の計測結果が返ると成功です。下表の速度は専用の計測時に比較します。

[QBE の準備](../../scripts/ci-cerune-qbe.cjs)には、Cargo が取得した Cerune に同梱された QBE 1.3 のアーカイブを使います。展開前に SHA-256 を照合します。配布サイトが停止している間も同じソースで検証できます。

[ループの計算を移す例](https://github.com/Cerune-Lang/Cerune/blob/4137e87aba321db6d0370c1874f0c050e21f1803/docs/design/ssa-licm.ja.md)は1行分の画素を作ります。[レジスタ再利用の観測例](https://github.com/Cerune-Lang/Cerune/blob/4137e87aba321db6d0370c1874f0c050e21f1803/docs/design/native-encoder.ja.md)では、書込みと省いた読込みを両方確認できます。

## 1 呼出しあたりの平均時間

下表は Linux でも ASM にジャンプ命令を追加し、ELF のシンボルを `objcopy` で変更していた時点の計測です。現在は Linux の両経路で `cerune_export_add` を直接呼びます。

Ryzen 9 5950X、[Cerune 4137e87a](https://github.com/Cerune-Lang/Cerune/commit/4137e87aba321db6d0370c1874f0c050e21f1803)、Release ビルドで OS ごとに 3 回起動しました。各セルは、1 回の起動ごとに求めた平均時間 3 つの中央値です。Windows x64 は Rust 1.98.0、Linux x64 は WSL Ubuntu、Rust 1.97.1、LLVM 用 Clang 18 を使いました。

| 経路 | Windows ns | Linux ns |
| --- | ---: | ---: |
| HIR | 1010.94 | 665.89 |
| MIR | 514.34 | 363.18 |
| SSA | 587.06 | 460.97 |
| SSA + `ssa-const-fold-v1` | 648.74 | 449.92 |
| SSA + `ssa-copy-elim-v1` | 596.33 | 462.60 |
| SSA + `ssa-sccp-v1` | 591.66 | 431.50 |
| SSA + `ssa-licm-v1` | 599.95 | 428.77 |
| VM | 461.66 | 279.28 |
| C | 4.01 | 5.32 |
| LLVM | 6.05 | 4.92 |
| QBE | 7.34 | 6.19 |
| WAT | 107.56 | 104.18 |

各セルは 1 回あたりの ns です。左から Windows と Linux の順に、同じ入力でレジスタ再利用を選んだ場合と見比べられます。

| 生成物と入力 | Windows | 再利用時 | Linux | 再利用時 |
| --- | ---: | ---: | ---: | ---: |
| ASM · MIR | 10.70 | 9.34 | 9.37 | 8.54 |
| ASM · SSA | 13.16 | 10.95 | 11.08 | 9.38 |
| ASM · SSA + `ssa-const-fold-v1` | 12.48 | 10.93 | 11.30 | 9.35 |
| ASM · SSA + `ssa-copy-elim-v1` | 12.24 | 12.30 | 11.00 | 9.37 |
| ASM · SSA + `ssa-sccp-v1` | 13.03 | 10.98 | 11.06 | 9.97 |
| ASM · SSA + `ssa-licm-v1` | 12.30 | 10.93 | 11.03 | 9.48 |
| Native Object · MIR | 10.65 | 9.32 | 9.39 | 8.53 |
| Native Object · SSA | 13.53 | 10.92 | 10.97 | 9.37 |
| Native Object · SSA + `ssa-const-fold-v1` | 12.61 | 12.09 | 12.41 | 9.39 |
| Native Object · SSA + `ssa-copy-elim-v1` | 12.29 | 10.99 | 10.92 | 9.43 |
| Native Object · SSA + `ssa-sccp-v1` | 14.35 | 10.92 | 10.91 | 9.42 |
| Native Object · SSA + `ssa-licm-v1` | 12.30 | 10.94 | 10.96 | 9.76 |

1 万回を 1 組とし、3 組の準備運転後に 10 組を計測します。各組で時計を止めた直後に、最後の値を参照値と照合します。実行時間の合計・最短・最長と、不一致の件数・最大絶対誤差をその場で更新するので、組数を増やしても集計用のメモリは一定です。1 回あたりの最小値は切り捨て、最大値は切り上げ、平均は合計時間を 10 万で割ります。1 組でも 0 ns なら `TooFastToMeasure` です。

`prepare_add_scalar_f64` は計測前に登録先を検索して、演算の対応状況と利用可否を確認します。表の時間には、選んだ関数の呼出し、引数の受渡し、戻り値の取得が含まれます。WAT はストアのロックも含みます。この例では `f64` の引数を直接足します。定数だけで計算できる式、整数のコピー、分岐、ループがないため、5 通りの SSA の時間差は実行のばらつきとして読んでください。コピー除去の効果は [2 つの整数を交換する例](https://github.com/Cerune-Lang/Cerune/blob/4137e87aba321db6d0370c1874f0c050e21f1803/docs/design/ssa-copy-elimination.ja.md) で測れます。定数伝播が効く場合は [パケットの標本数を集計する例](https://github.com/Cerune-Lang/Cerune/blob/4137e87aba321db6d0370c1874f0c050e21f1803/docs/design/ssa-sccp.ja.md) を使います。Cerune 内でループの所要時間を測る場合は [std:time の例](https://github.com/Cerune-Lang/Cerune/blob/4137e87aba321db6d0370c1874f0c050e21f1803/experiments/timing/README.md) を参照してください。

以前は加算のたびに登録一覧を先頭から調べていたため、後で登録した経路ほど検索に時間がかかりました。Windows の ASM + SSA は検索込みで 66.00 ns、準備後の呼出しで 12.45 ns でした。生成コードは同一です。旧方式の記録と比較するときはこの差を考慮してください。
