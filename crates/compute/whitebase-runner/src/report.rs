use whitebase_core::{BackendKind, ComputeError};

/// 反復実行の計測結果です。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimingSummary {
    /// 計測回数。
    pub iterations: usize,

    /// 合計実行時間。
    pub total_nanoseconds: u128,

    /// 最短実行時間。スカラーの一括計測では 1 回あたりの下限を切り捨てで表します。
    pub minimum_nanoseconds: u128,

    /// 最長実行時間。スカラーの一括計測では 1 回あたりの上限を切り上げで表します。
    pub maximum_nanoseconds: u128,

    /// 平均実行時間。
    pub mean_nanoseconds: f64,
}

/// ベンチマークの時間計測結果です。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TimingMeasurement {
    /// 全iterationの実行時間を計測できました。
    Measured(TimingSummary),

    /// 1つ以上のiterationがタイマー分解能未満でした。
    ///
    /// 演算自体は成功していますが、現在のタイマーでは
    /// 単発実行時間を正しく表現できません。
    TooFastToMeasure,
}

/// 参照結果との比較結果です。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComparisonSummary {
    /// 全要素が許容誤差内で一致したかどうか。
    pub matches_reference: bool,

    /// 一致しなかった要素数。
    pub mismatch_count: usize,

    /// 検出された最大絶対誤差。
    pub maximum_absolute_error: f64,
}

/// 各バックエンドの実行状態です。
#[derive(Debug, Clone, PartialEq)]
pub enum BackendRunStatus {
    /// 計測と結果比較に成功しました。
    Completed {
        timing: TimingMeasurement,
        comparison: ComparisonSummary,
    },

    /// 現在の環境では利用できません。
    Unavailable,

    /// バックエンドの実行に失敗しました。
    Failed { error: ComputeError },
}

/// 1つのバックエンドに対するRunnerの結果です。
#[derive(Debug, Clone, PartialEq)]
pub struct BackendRunResult {
    /// 実行対象のバックエンド。
    pub backend: BackendKind,

    /// 実行結果。
    pub status: BackendRunStatus,
}

/// `f64`値と、そのIEEE 754ビット表現です。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct F64Value {
    /// 観測した`f64`値。
    pub value: f64,

    /// `f64::to_bits`で取得したビット表現。
    pub bits: u64,
}

impl F64Value {
    /// 値とビット表現をまとめて生成します。
    #[must_use]
    pub fn new(value: f64) -> Self {
        Self {
            value,
            bits: value.to_bits(),
        }
    }
}

/// `f64`スカラー加算の観測レポートです。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AddScalarF64Report {
    /// 実行したバックエンド。
    pub backend: BackendKind,

    /// 左辺の値とビット表現。
    pub lhs: F64Value,

    /// 右辺の値とビット表現。
    pub rhs: F64Value,

    /// 加算結果とビット表現。
    pub result: F64Value,
}

/// `f64`スカラー加算の1バックエンド分の実行状態です。
#[derive(Debug, Clone, PartialEq)]
pub enum ScalarF64BackendStatus {
    /// 実行に成功しました。
    Completed {
        /// バックエンドが返した値とビット表現。
        result: F64Value,

        /// 選んだ実行経路の結果または十進加算の参照値とビット単位で一致したかどうか。
        matches_reference_bits: bool,
    },

    /// 現在の環境では利用できません。
    Unavailable,

    /// バックエンドの実行に失敗しました。
    Failed { error: ComputeError },
}

/// 1バックエンド分の`f64`スカラー加算観測結果です。
#[derive(Debug, Clone, PartialEq)]
pub struct ScalarF64BackendObservation {
    /// 実行対象のバックエンド。
    pub backend: BackendKind,

    /// バックエンドごとの実行状態。
    pub status: ScalarF64BackendStatus,
}

/// 対応する全バックエンドを横断した`f64`スカラー加算観測レポートです。
#[derive(Debug, Clone, PartialEq)]
pub struct ScalarF64ObservationReport {
    /// ユーザーが入力した左辺の10進文字列。
    pub lhs_input: String,

    /// ユーザーが入力した右辺の10進文字列。
    pub rhs_input: String,

    /// 左辺を`f64`へ変換した値とビット表現。
    pub lhs: F64Value,

    /// 右辺を`f64`へ変換した値とビット表現。
    pub rhs: F64Value,

    /// 入力文字列を10進数として正確に加算した結果。
    pub decimal_reference: String,

    /// 正確な10進加算結果を最も近い`f64`へ丸めた参照値。
    pub reference: F64Value,

    /// 各バックエンドの実行結果。
    pub results: Vec<ScalarF64BackendObservation>,

    /// 実行に成功した全バックエンドの結果ビットが一致したかどうか。
    ///
    /// 実行に成功したバックエンドがない場合は`false`です。
    pub all_backends_match: bool,
}

/// `f32`配列加算の計測・比較レポートです。
#[derive(Debug, Clone, PartialEq)]
pub struct AddF32Report {
    /// 入力配列の要素数。
    pub input_length: usize,

    /// 比較基準に使用したバックエンド。
    pub reference_backend: BackendKind,

    /// ウォームアップ回数。
    pub warmup_iterations: usize,

    /// 計測回数。
    pub measured_iterations: usize,

    /// 結果比較時の絶対誤差許容値。
    pub absolute_tolerance: f32,

    /// 各バックエンドの実行結果。
    pub results: Vec<BackendRunResult>,
}

/// `f64`配列加算の計測・比較レポートです。
#[derive(Debug, Clone, PartialEq)]
pub struct AddF64Report {
    /// 入力配列の要素数。
    pub input_length: usize,

    /// 比較基準に使用したバックエンド。
    pub reference_backend: BackendKind,

    /// ウォームアップ回数。
    pub warmup_iterations: usize,

    /// 計測回数。
    pub measured_iterations: usize,

    /// 結果比較時の絶対誤差許容値。
    pub absolute_tolerance: f64,

    /// 各バックエンドの実行結果。
    pub results: Vec<BackendRunResult>,
}

/// `f64`配列合計の計測・比較レポートです。
#[derive(Debug, Clone, PartialEq)]
pub struct SumF64Report {
    /// 入力配列の要素数。
    pub input_length: usize,

    /// 比較基準に使用したバックエンド。
    pub reference_backend: BackendKind,

    /// 参照バックエンドが返した合計値。
    pub reference_result: F64Value,

    /// ウォームアップ回数。
    pub warmup_iterations: usize,

    /// 計測回数。
    pub measured_iterations: usize,

    /// 結果比較時の絶対誤差許容値。
    pub absolute_tolerance: f64,

    /// 各バックエンドの実行結果。
    pub results: Vec<BackendRunResult>,
}
