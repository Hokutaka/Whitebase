use std::collections::HashSet;
use std::hint::black_box;
use std::time::Duration;

use web_time::Instant;

use whitebase_core::{BackendKind, ComputeError, OperationKind, Whitebase};

use crate::{
    AddF32Report, AddF64Report, AddScalarF64Report, BackendRunResult, BackendRunStatus,
    ComparisonSummary, F64Value, MAX_ITERATIONS, RunnerConfig, RunnerError,
    ScalarF64BackendObservation, ScalarF64BackendStatus, ScalarF64ObservationReport, SumF64Report,
    TimingMeasurement, TimingSummary, decimal::ExactDecimal,
};

pub(crate) const SCALAR_F64_BATCH_SIZE: usize = 10_000;

/// Whitebase Coreを利用して演算の反復実行、計測、比較を行います。
pub struct Runner {
    whitebase: Whitebase,
}

impl Runner {
    /// 標準構成のWhitebase Coreを使うRunnerを生成します。
    #[must_use]
    pub fn new() -> Self {
        Self {
            whitebase: Whitebase::new(),
        }
    }

    /// 指定されたバックエンドで`f64`スカラー加算を実行し、
    /// 入力と結果のビット表現を返します。
    pub fn run_add_scalar_f64(
        &self,
        backend: BackendKind,
        lhs: f64,
        rhs: f64,
    ) -> Result<AddScalarF64Report, RunnerError> {
        let result = self.whitebase.add_scalar_f64(backend, lhs, rhs)?;

        Ok(AddScalarF64Report {
            backend,
            lhs: F64Value::new(lhs),
            rhs: F64Value::new(rhs),
            result: F64Value::new(result),
        })
    }

    /// 選んだ経路で 1 回ずつ加算し、参照経路の結果と 64 ビットすべてを照合します。
    /// 同じ対象が複数回指定されたときは最初の位置に 1 回だけ記録します。
    pub fn compare_add_scalar_f64(
        &self,
        lhs: f64,
        rhs: f64,
        reference: BackendKind,
        targets: &[BackendKind],
    ) -> Result<(AddScalarF64Report, Vec<ScalarF64BackendObservation>), RunnerError> {
        let targets = validate_and_deduplicate_backends(targets)?;
        self.validate_reference_backend(reference)?;
        let report = self.run_add_scalar_f64(reference, lhs, rhs)?;
        let available = targets.into_iter().map(|kind| {
            let available = self.whitebase.backend_info(kind).is_ok_and(|i| i.available);
            (kind, available)
        });
        let observations = observe_scalar_f64_backends(available, report.result, |kind| {
            if kind == reference {
                Ok(report.result)
            } else {
                self.run_add_scalar_f64(kind, lhs, rhs).map(|r| r.result)
            }
        })?;
        Ok((report, observations))
    }

    /// `AddScalarF64`に対応する全バックエンドで`f64`スカラー加算を反復実行し、
    /// 1呼び出しあたりの実行時間と参照結果との比較結果を返します。
    ///
    /// 単発のスカラー加算はタイマー分解能より短い可能性があるため、
    /// 各計測iterationでは複数回をまとめて実行して計測します。
    pub fn run_add_scalar_f64_benchmark(
        &self,
        lhs: f64,
        rhs: f64,
        config: &RunnerConfig,
    ) -> Result<Vec<BackendRunResult>, RunnerError> {
        let backends = self
            .whitebase
            .backends()
            .into_iter()
            .filter(|info| info.capabilities.supports(OperationKind::AddScalarF64))
            .map(|info| info.kind)
            .collect::<Vec<_>>();

        self.measure_add_scalar_f64(lhs, rhs, &backends, config)
    }

    /// 指定した経路だけを指定順に測定します。重複した名前は最初の 1 件を使います。
    pub fn measure_add_scalar_f64(
        &self,
        lhs: f64,
        rhs: f64,
        targets: &[BackendKind],
        config: &RunnerConfig,
    ) -> Result<Vec<BackendRunResult>, RunnerError> {
        validate_iteration_config(config)?;
        validate_absolute_tolerance(config.absolute_tolerance_f64)?;
        let backends = validate_and_deduplicate_backends(targets)?;
        self.validate_reference_backend(config.reference_backend)?;
        let reference_result = self
            .whitebase
            .add_scalar_f64(config.reference_backend, lhs, rhs)?;
        let mut results = Vec::with_capacity(backends.len());

        for backend in backends {
            results.push(self.run_backend_scalar_f64(backend, lhs, rhs, reference_result, config));
        }

        Ok(results)
    }

    /// 入力文字列を10進数として正確に加算しつつ、
    /// 対応する全スカラーバックエンドの`f64`結果を横断して観測します。
    pub fn observe_add_scalar_f64(
        &self,
        lhs_input: &str,
        rhs_input: &str,
    ) -> Result<ScalarF64ObservationReport, RunnerError> {
        let lhs_decimal = ExactDecimal::parse("lhs", lhs_input)?;
        let rhs_decimal = ExactDecimal::parse("rhs", rhs_input)?;

        let lhs = parse_finite_f64("lhs", lhs_input)?;
        let rhs = parse_finite_f64("rhs", rhs_input)?;

        let decimal_reference = lhs_decimal.add(&rhs_decimal).to_canonical_string();
        let reference_value = decimal_reference.parse::<f64>().map_err(|_| {
            RunnerError::ScalarF64ReferenceOutOfRange {
                value: decimal_reference.clone(),
            }
        })?;

        if !reference_value.is_finite() {
            return Err(RunnerError::ScalarF64ReferenceOutOfRange {
                value: decimal_reference,
            });
        }

        let reference = F64Value::new(reference_value);
        let backends = self
            .whitebase
            .backends()
            .into_iter()
            .filter(|info| info.capabilities.supports(OperationKind::AddScalarF64))
            .map(|info| (info.kind, info.available));

        let results = observe_scalar_f64_backends(backends, reference, |backend| {
            self.run_add_scalar_f64(backend, lhs, rhs)
                .map(|report| report.result)
        })?;

        let mut completed_result_bits = results.iter().filter_map(|observation| match &observation
            .status
        {
            ScalarF64BackendStatus::Completed { result, .. } => Some(result.bits),
            ScalarF64BackendStatus::Unavailable | ScalarF64BackendStatus::Failed { .. } => None,
        });

        let first_result_bits = completed_result_bits.next();
        let all_backends_match = first_result_bits
            .is_some_and(|bits| completed_result_bits.all(|result_bits| result_bits == bits));

        Ok(ScalarF64ObservationReport {
            lhs_input: lhs_input.trim().to_owned(),
            rhs_input: rhs_input.trim().to_owned(),
            lhs: F64Value::new(lhs),
            rhs: F64Value::new(rhs),
            decimal_reference,
            reference,
            results,
            all_backends_match,
        })
    }

    /// 指定されたバックエンドで`f32`配列加算を実行し、
    /// 計測結果と比較結果を返します。
    pub fn run_add_f32(
        &self,
        lhs: &[f32],
        rhs: &[f32],
        config: &RunnerConfig,
    ) -> Result<AddF32Report, RunnerError> {
        validate_iteration_config(config)?;
        validate_absolute_tolerance(f64::from(config.absolute_tolerance))?;
        ComputeError::validate_lengths(lhs.len(), rhs.len(), lhs.len())?;
        self.validate_reference_backend(config.reference_backend)?;

        let mut reference_output = vec![0.0; lhs.len()];

        self.whitebase
            .add_f32(config.reference_backend, lhs, rhs, &mut reference_output)?;

        let backends = validate_and_deduplicate_backends(&config.backends)?;
        let mut results = Vec::with_capacity(backends.len());

        for backend in backends {
            results.push(self.run_backend_f32(backend, lhs, rhs, &reference_output, config));
        }

        Ok(AddF32Report {
            input_length: lhs.len(),
            reference_backend: config.reference_backend,
            warmup_iterations: config.warmup_iterations,
            measured_iterations: config.measured_iterations,
            absolute_tolerance: config.absolute_tolerance,
            results,
        })
    }

    /// 指定されたバックエンドで`f64`配列加算を実行し、
    /// 計測結果と比較結果を返します。
    pub fn run_add_f64(
        &self,
        lhs: &[f64],
        rhs: &[f64],
        config: &RunnerConfig,
    ) -> Result<AddF64Report, RunnerError> {
        validate_iteration_config(config)?;
        validate_absolute_tolerance(config.absolute_tolerance_f64)?;
        ComputeError::validate_lengths(lhs.len(), rhs.len(), lhs.len())?;
        self.validate_reference_backend(config.reference_backend)?;

        let mut reference_output = vec![0.0; lhs.len()];

        self.whitebase
            .add_f64(config.reference_backend, lhs, rhs, &mut reference_output)?;

        let backends = validate_and_deduplicate_backends(&config.backends)?;
        let mut results = Vec::with_capacity(backends.len());

        for backend in backends {
            results.push(self.run_backend_f64(backend, lhs, rhs, &reference_output, config));
        }

        Ok(AddF64Report {
            input_length: lhs.len(),
            reference_backend: config.reference_backend,
            warmup_iterations: config.warmup_iterations,
            measured_iterations: config.measured_iterations,
            absolute_tolerance: config.absolute_tolerance_f64,
            results,
        })
    }

    /// 指定されたバックエンドで`f64`配列の合計を計測し、
    /// 参照バックエンドの結果と比較します。
    pub fn run_sum_f64(
        &self,
        input: &[f64],
        config: &RunnerConfig,
    ) -> Result<SumF64Report, RunnerError> {
        validate_common_config(config)?;
        validate_absolute_tolerance(config.absolute_tolerance_f64)?;
        self.validate_reference_backend(config.reference_backend)?;

        let reference_result = self.whitebase.sum_f64(config.reference_backend, input)?;
        let backends = validate_and_deduplicate_backends(&config.backends)?;
        let mut results = Vec::with_capacity(backends.len());

        for backend in backends {
            results.push(self.run_backend_sum_f64(backend, input, reference_result, config));
        }

        Ok(SumF64Report {
            input_length: input.len(),
            reference_backend: config.reference_backend,
            reference_result: F64Value::new(reference_result),
            warmup_iterations: config.warmup_iterations,
            measured_iterations: config.measured_iterations,
            absolute_tolerance: config.absolute_tolerance_f64,
            results,
        })
    }

    fn validate_reference_backend(&self, backend: BackendKind) -> Result<(), RunnerError> {
        let reference_info = self.whitebase.backend_info(backend)?;

        if !reference_info.available {
            return Err(RunnerError::ReferenceBackendUnavailable { backend });
        }

        Ok(())
    }

    /// 1つのバックエンドで`f64`スカラー加算をバッチ計測し、
    /// 参照結果との比較結果を生成します。
    fn run_backend_scalar_f64(
        &self,
        backend: BackendKind,
        lhs: f64,
        rhs: f64,
        reference_result: f64,
        config: &RunnerConfig,
    ) -> BackendRunResult {
        let add = match self.whitebase.prepare_add_scalar_f64(backend) {
            Ok(add) => add,
            Err(ComputeError::BackendUnavailable { .. }) => {
                return unavailable_backend_result(backend);
            }
            Err(error) => return failed_backend_result(backend, error),
        };
        for _ in 0..config.warmup_iterations {
            for _ in 0..SCALAR_F64_BATCH_SIZE {
                if let Err(error) = add(black_box(lhs), black_box(rhs)) {
                    return failed_backend_result(backend, error);
                }
            }
        }

        let measured_iterations = config.measured_iterations.min(MAX_ITERATIONS);
        let mut timings = Timings::default();
        let mut comparison = ComparisonSummary::empty();
        let mut output = None;

        for _ in 0..measured_iterations {
            let started_at = Instant::now();

            for _ in 0..SCALAR_F64_BATCH_SIZE {
                match add(black_box(lhs), black_box(rhs)) {
                    Ok(value) => output = Some(black_box(value)),
                    Err(error) => return failed_backend_result(backend, error),
                }
            }

            timings.record(started_at.elapsed());
            comparison.record_f64(
                output.expect("nonempty scalar batch"),
                reference_result,
                config.absolute_tolerance_f64,
            );
        }

        BackendRunResult {
            backend,
            status: BackendRunStatus::Completed {
                timing: timings.summary(SCALAR_F64_BATCH_SIZE),
                comparison,
            },
        }
    }

    fn run_backend_f32(
        &self,
        backend: BackendKind,
        lhs: &[f32],
        rhs: &[f32],
        reference_output: &[f32],
        config: &RunnerConfig,
    ) -> BackendRunResult {
        let info = match self.whitebase.backend_info(backend) {
            Ok(info) => info,
            Err(error) => return failed_backend_result(backend, error),
        };

        if !info.available {
            return unavailable_backend_result(backend);
        }

        let mut output = vec![0.0; lhs.len()];

        for _ in 0..config.warmup_iterations {
            if let Err(error) = self.whitebase.add_f32(
                backend,
                black_box(lhs),
                black_box(rhs),
                black_box(output.as_mut_slice()),
            ) {
                return failed_backend_result(backend, error);
            }
        }

        let measured_iterations = config.measured_iterations.min(MAX_ITERATIONS);
        let mut timings = Timings::default();

        for _ in 0..measured_iterations {
            let started_at = Instant::now();
            let result = self.whitebase.add_f32(
                backend,
                black_box(lhs),
                black_box(rhs),
                black_box(output.as_mut_slice()),
            );
            let elapsed = started_at.elapsed();

            if let Err(error) = result {
                return failed_backend_result(backend, error);
            }

            timings.record(elapsed);
        }

        BackendRunResult {
            backend,
            status: BackendRunStatus::Completed {
                timing: timings.summary(1),
                comparison: compare_outputs_f32(
                    &output,
                    reference_output,
                    config.absolute_tolerance,
                ),
            },
        }
    }

    fn run_backend_f64(
        &self,
        backend: BackendKind,
        lhs: &[f64],
        rhs: &[f64],
        reference_output: &[f64],
        config: &RunnerConfig,
    ) -> BackendRunResult {
        let info = match self.whitebase.backend_info(backend) {
            Ok(info) => info,
            Err(error) => return failed_backend_result(backend, error),
        };

        if !info.available {
            return unavailable_backend_result(backend);
        }

        let mut output = vec![0.0; lhs.len()];

        for _ in 0..config.warmup_iterations {
            if let Err(error) = self.whitebase.add_f64(
                backend,
                black_box(lhs),
                black_box(rhs),
                black_box(output.as_mut_slice()),
            ) {
                return failed_backend_result(backend, error);
            }
        }

        let measured_iterations = config.measured_iterations.min(MAX_ITERATIONS);
        let mut timings = Timings::default();

        for _ in 0..measured_iterations {
            let started_at = Instant::now();
            let result = self.whitebase.add_f64(
                backend,
                black_box(lhs),
                black_box(rhs),
                black_box(output.as_mut_slice()),
            );
            let elapsed = started_at.elapsed();

            if let Err(error) = result {
                return failed_backend_result(backend, error);
            }

            timings.record(elapsed);
        }

        BackendRunResult {
            backend,
            status: BackendRunStatus::Completed {
                timing: timings.summary(1),
                comparison: compare_outputs_f64(
                    &output,
                    reference_output,
                    config.absolute_tolerance_f64,
                ),
            },
        }
    }

    fn run_backend_sum_f64(
        &self,
        backend: BackendKind,
        input: &[f64],
        reference_result: f64,
        config: &RunnerConfig,
    ) -> BackendRunResult {
        let info = match self.whitebase.backend_info(backend) {
            Ok(info) => info,
            Err(error) => return failed_backend_result(backend, error),
        };

        if !info.available {
            return unavailable_backend_result(backend);
        }

        for _ in 0..config.warmup_iterations {
            if let Err(error) = self.whitebase.sum_f64(backend, black_box(input)) {
                return failed_backend_result(backend, error);
            }
        }

        let measured_iterations = config.measured_iterations.min(MAX_ITERATIONS);
        let mut timings = Timings::default();
        let mut output = None;

        for _ in 0..measured_iterations {
            let started_at = Instant::now();
            let result = self.whitebase.sum_f64(backend, black_box(input));
            let elapsed = started_at.elapsed();

            match result {
                Ok(value) => output = Some(black_box(value)),
                Err(error) => return failed_backend_result(backend, error),
            }

            timings.record(elapsed);
        }

        let output = output.expect("measured iterations are validated");

        BackendRunResult {
            backend,
            status: BackendRunStatus::Completed {
                timing: timings.summary(1),
                comparison: compare_outputs_f64(
                    std::slice::from_ref(&output),
                    std::slice::from_ref(&reference_result),
                    config.absolute_tolerance_f64,
                ),
            },
        }
    }
}

impl Default for Runner {
    fn default() -> Self {
        Self::new()
    }
}

fn observe_scalar_f64_backends<I, F>(
    backends: I,
    reference: F64Value,
    mut run_backend: F,
) -> Result<Vec<ScalarF64BackendObservation>, RunnerError>
where
    I: IntoIterator<Item = (BackendKind, bool)>,
    F: FnMut(BackendKind) -> Result<F64Value, RunnerError>,
{
    let mut results = Vec::new();

    for (backend, available) in backends {
        let status = if !available {
            ScalarF64BackendStatus::Unavailable
        } else {
            match run_backend(backend) {
                Ok(result) => ScalarF64BackendStatus::Completed {
                    matches_reference_bits: result.bits == reference.bits,
                    result,
                },
                Err(RunnerError::Compute { error }) => ScalarF64BackendStatus::Failed { error },
                Err(error) => return Err(error),
            }
        };

        results.push(ScalarF64BackendObservation { backend, status });
    }

    Ok(results)
}

fn parse_finite_f64(name: &'static str, input: &str) -> Result<f64, RunnerError> {
    let value = input
        .trim()
        .parse::<f64>()
        .map_err(|_| RunnerError::InvalidScalarF64Input {
            name,
            value: input.to_owned(),
            reason: "value must be parseable as f64".to_owned(),
        })?;

    if !value.is_finite() {
        return Err(RunnerError::InvalidScalarF64Input {
            name,
            value: input.to_owned(),
            reason: "value must be finite".to_owned(),
        });
    }

    Ok(value)
}

fn validate_common_config(config: &RunnerConfig) -> Result<(), RunnerError> {
    if config.backends.is_empty() {
        return Err(RunnerError::NoBackends);
    }

    validate_iteration_config(config)
}

fn validate_iteration_config(config: &RunnerConfig) -> Result<(), RunnerError> {
    if config.warmup_iterations > MAX_ITERATIONS {
        return Err(RunnerError::WarmupIterationsTooLarge {
            maximum: MAX_ITERATIONS,
        });
    }

    if config.measured_iterations > MAX_ITERATIONS {
        return Err(RunnerError::MeasuredIterationsTooLarge {
            maximum: MAX_ITERATIONS,
        });
    }

    if config.measured_iterations == 0 {
        return Err(RunnerError::ZeroMeasuredIterations);
    }

    Ok(())
}

fn validate_absolute_tolerance(value: f64) -> Result<(), RunnerError> {
    if !value.is_finite() || value < 0.0 {
        return Err(RunnerError::InvalidAbsoluteTolerance { value });
    }

    Ok(())
}

fn validate_and_deduplicate_backends(
    backends: &[BackendKind],
) -> Result<Vec<BackendKind>, RunnerError> {
    let backends = unique_backends(backends);

    if backends.is_empty() {
        return Err(RunnerError::NoBackends);
    }

    Ok(backends)
}

fn unique_backends(backends: &[BackendKind]) -> Vec<BackendKind> {
    let mut seen = HashSet::new();

    backends
        .iter()
        .copied()
        .filter(|backend| seen.insert(*backend))
        .collect()
}

fn unavailable_backend_result(backend: BackendKind) -> BackendRunResult {
    BackendRunResult {
        backend,
        status: BackendRunStatus::Unavailable,
    }
}

fn failed_backend_result(backend: BackendKind, error: ComputeError) -> BackendRunResult {
    BackendRunResult {
        backend,
        status: BackendRunStatus::Failed { error },
    }
}

// Update these counters only after the timed operation has finished.
#[derive(Default)]
struct Timings {
    samples: usize,
    total: u128,
    minimum: u128,
    maximum: u128,
}

impl Timings {
    fn record(&mut self, elapsed: Duration) {
        let ns = elapsed.as_nanos();
        self.total += ns;
        self.minimum = if self.samples == 0 {
            ns
        } else {
            self.minimum.min(ns)
        };
        self.maximum = self.maximum.max(ns);
        self.samples += 1;
    }

    fn summary(&self, batch_size: usize) -> TimingMeasurement {
        if self.minimum == 0 {
            return TimingMeasurement::TooFastToMeasure;
        }
        let iterations = self.samples * batch_size;
        TimingMeasurement::Measured(TimingSummary {
            iterations,
            total_nanoseconds: self.total,
            minimum_nanoseconds: self.minimum / batch_size as u128,
            maximum_nanoseconds: self.maximum.div_ceil(batch_size as u128),
            mean_nanoseconds: self.total as f64 / iterations as f64,
        })
    }
}

fn compare_outputs_f32(actual: &[f32], reference: &[f32], tolerance: f32) -> ComparisonSummary {
    let mut mismatch_count = 0;
    let mut maximum_absolute_error = 0.0_f64;

    for (&actual_value, &reference_value) in actual.iter().zip(reference) {
        let exact_match = actual_value.to_bits() == reference_value.to_bits();
        let both_nan = actual_value.is_nan() && reference_value.is_nan();
        let absolute_error = if exact_match || both_nan {
            0.0
        } else if actual_value.is_finite() && reference_value.is_finite() {
            f64::from((actual_value - reference_value).abs())
        } else {
            f64::INFINITY
        };

        maximum_absolute_error = maximum_absolute_error.max(absolute_error);

        let within_tolerance = actual_value.is_finite()
            && reference_value.is_finite()
            && absolute_error <= f64::from(tolerance);

        if !exact_match && !both_nan && !within_tolerance {
            mismatch_count += 1;
        }
    }

    ComparisonSummary {
        matches_reference: mismatch_count == 0,
        mismatch_count,
        maximum_absolute_error,
    }
}

impl ComparisonSummary {
    fn empty() -> Self {
        Self {
            matches_reference: true,
            mismatch_count: 0,
            maximum_absolute_error: 0.0,
        }
    }

    fn record_f64(&mut self, actual_value: f64, reference_value: f64, tolerance: f64) {
        let exact_match = actual_value.to_bits() == reference_value.to_bits();
        let both_nan = actual_value.is_nan() && reference_value.is_nan();
        let absolute_error = if exact_match || both_nan {
            0.0
        } else if actual_value.is_finite() && reference_value.is_finite() {
            (actual_value - reference_value).abs()
        } else {
            f64::INFINITY
        };

        self.maximum_absolute_error = self.maximum_absolute_error.max(absolute_error);

        let within_tolerance =
            actual_value.is_finite() && reference_value.is_finite() && absolute_error <= tolerance;

        if !exact_match && !both_nan && !within_tolerance {
            self.matches_reference = false;
            self.mismatch_count += 1;
        }
    }
}

fn compare_outputs_f64(actual: &[f64], reference: &[f64], tolerance: f64) -> ComparisonSummary {
    let mut summary = ComparisonSummary::empty();
    for (&a, &b) in actual.iter().zip(reference) {
        summary.record_f64(a, b, tolerance);
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_duplicate_backends_without_reordering() {
        let backends = unique_backends(&[
            BackendKind::RustScalar,
            BackendKind::CppScalar,
            BackendKind::RustScalar,
        ]);

        assert_eq!(
            backends,
            vec![BackendKind::RustScalar, BackendKind::CppScalar]
        );
    }

    #[test]
    fn detects_f32_result_mismatches() {
        let actual = [1.0, 2.5, 3.0];
        let reference = [1.0, 2.0, 3.0];

        let comparison = compare_outputs_f32(&actual, &reference, 0.01);

        assert!(!comparison.matches_reference);
        assert_eq!(comparison.mismatch_count, 1);
        assert_eq!(comparison.maximum_absolute_error, 0.5);
    }

    #[test]
    fn detects_f64_result_mismatches() {
        let actual = [1.0, 2.000_000_000_002, 3.0];
        let reference = [1.0, 2.0, 3.0];

        let comparison = compare_outputs_f64(&actual, &reference, 1.0e-13);

        assert!(!comparison.matches_reference);
        assert_eq!(comparison.mismatch_count, 1);
        assert!(comparison.maximum_absolute_error > 1.0e-12);
    }

    #[test]
    fn observes_exact_decimal_reference_for_point_one_plus_point_two() {
        let report = Runner::new()
            .observe_add_scalar_f64("0.1", "0.2")
            .expect("scalar f64 observation must succeed");

        assert_eq!(report.decimal_reference, "0.3");
        assert_eq!(report.reference.bits, 0x3fd3_3333_3333_3333);
        assert!(!report.results.is_empty());
        assert!(report.all_backends_match);

        let completed = report
            .results
            .iter()
            .filter_map(|observation| match &observation.status {
                ScalarF64BackendStatus::Completed {
                    result,
                    matches_reference_bits,
                } => Some((result, *matches_reference_bits)),
                ScalarF64BackendStatus::Unavailable | ScalarF64BackendStatus::Failed { .. } => None,
            });

        let completed: Vec<_> = completed.collect();

        assert!(!completed.is_empty());
        assert!(completed.iter().all(|(result, matches_reference_bits)| {
            result.bits == 0x3fd3_3333_3333_3334 && !matches_reference_bits
        }));
    }

    #[test]
    fn scalar_observation_rejects_non_finite_inputs() {
        let error = Runner::new()
            .observe_add_scalar_f64("NaN", "0.2")
            .expect_err("NaN must be rejected");

        assert!(matches!(
            error,
            RunnerError::InvalidScalarF64Input { name: "lhs", .. }
        ));
    }

    fn summarize_timings(durations: &[Duration]) -> TimingMeasurement {
        let mut timings = Timings::default();
        for &d in durations {
            timings.record(d);
        }
        timings.summary(1)
    }

    #[test]
    fn reports_timing_as_too_fast_when_any_sample_is_zero() {
        let durations = [
            Duration::from_micros(100),
            Duration::ZERO,
            Duration::from_micros(200),
        ];

        assert_eq!(
            summarize_timings(&durations),
            TimingMeasurement::TooFastToMeasure
        );
    }

    #[test]
    fn summarizes_timings_when_all_samples_are_measurable() {
        let durations = [Duration::from_micros(100), Duration::from_micros(200)];

        let TimingMeasurement::Measured(summary) = summarize_timings(&durations) else {
            panic!("timing must be measurable");
        };

        assert_eq!(summary.minimum_nanoseconds, 100_000);
        assert_eq!(summary.maximum_nanoseconds, 200_000);
    }

    #[test]
    fn scalar_batch_bounds_include_fractional_nanoseconds() {
        let mut timings = Timings::default();
        timings.record(Duration::from_nanos(37));
        let time = timings.summary(2);
        let crate::TimingMeasurement::Measured(t) = time else {
            panic!()
        };
        assert_eq!(
            (
                t.minimum_nanoseconds,
                t.mean_nanoseconds,
                t.maximum_nanoseconds
            ),
            (18, 18.5, 19)
        );
    }

    #[test]
    fn scalar_samples_keep_early_errors_and_time_every_batch() {
        let mut timings = Timings::default();
        let mut comparison = ComparisonSummary::empty();
        for (ns, output) in [(49, 4.0), (33, 1.5), (41, 2.0)] {
            timings.record(Duration::from_nanos(ns));
            comparison.record_f64(output, 2.0, 0.5);
        }
        assert_eq!(
            timings.summary(2),
            TimingMeasurement::Measured(TimingSummary {
                iterations: 6,
                total_nanoseconds: 123,
                minimum_nanoseconds: 16,
                maximum_nanoseconds: 25,
                mean_nanoseconds: 20.5
            })
        );
        assert!(!comparison.matches_reference);
        assert_eq!(comparison.mismatch_count, 1);
        assert_eq!(comparison.maximum_absolute_error, 2.0);
        timings.record(Duration::ZERO);
        assert_eq!(timings.summary(2), TimingMeasurement::TooFastToMeasure);
    }

    #[test]
    fn scalar_measurement_checks_the_limit_before_preparing_a_backend() {
        for count in [MAX_ITERATIONS + 1, usize::MAX] {
            let config = RunnerConfig {
                measured_iterations: count,
                ..RunnerConfig::default()
            };
            assert!(matches!(
                Runner::new().measure_add_scalar_f64(1.0, 2.0, &[], &config),
                Err(RunnerError::MeasuredIterationsTooLarge {
                    maximum: MAX_ITERATIONS
                })
            ));
        }
        let mut timings = Timings::default();
        for _ in 0..MAX_ITERATIONS {
            timings.record(Duration::from_nanos(1));
        }
        let TimingMeasurement::Measured(t) = timings.summary(SCALAR_F64_BATCH_SIZE) else {
            panic!()
        };
        assert_eq!(t.iterations, MAX_ITERATIONS * SCALAR_F64_BATCH_SIZE);
        assert_eq!(t.total_nanoseconds, MAX_ITERATIONS as u128);
    }

    #[test]
    fn measures_only_requested_backends_in_first_seen_order() {
        use BackendKind::*;
        let config = RunnerConfig {
            reference_backend: CeruneVm,
            warmup_iterations: 0,
            measured_iterations: 1,
            ..RunnerConfig::default()
        };
        let rows = Runner::new()
            .measure_add_scalar_f64(0.1, 0.2, &[CeruneHir, CeruneHir, RustScalar], &config)
            .unwrap();
        assert_eq!(
            rows.iter().map(|r| r.backend).collect::<Vec<_>>(),
            [CeruneHir, RustScalar]
        );
        for row in rows {
            assert!(
                matches!(row.status,BackendRunStatus::Completed{comparison,..} if comparison.matches_reference)
            );
        }
    }

    #[test]
    fn compares_cerune_executors_with_a_selected_reference() {
        use BackendKind::*;
        let runner = Runner::new();
        let targets = [
            CeruneHir,
            CeruneMir,
            CeruneSsa,
            CeruneSsaConstFoldV1,
            CeruneSsaCopyElimV1,
            CeruneSsaSccpV1,
            CeruneVm,
            CeruneHir,
        ];
        for (lhs, rhs) in [
            (0.1, 0.2),
            (-0.0, -0.0),
            (f64::MIN_POSITIVE, -f64::MIN_POSITIVE),
        ] {
            let (reference, observations) = runner
                .compare_add_scalar_f64(lhs, rhs, CeruneVm, &targets)
                .unwrap();
            assert_eq!(reference.result.bits, (lhs + rhs).to_bits());
            assert_eq!(observations.len(), targets.len() - 1);
            for (kind, o) in targets.into_iter().zip(observations) {
                assert_eq!(kind, o.backend);
                assert!(
                    matches!(
                        o.status,
                        ScalarF64BackendStatus::Completed {
                            matches_reference_bits: true,
                            ..
                        }
                    ),
                    "{o:?}"
                );
            }
        }
        assert!(matches!(
            runner.compare_add_scalar_f64(1.0, 2.0, CeruneHir, &[]),
            Err(RunnerError::NoBackends)
        ));
    }

    #[test]
    fn observes_cerune_vm_scalar_f64_result() {
        let report = Runner::new()
            .run_add_scalar_f64(BackendKind::CeruneVm, 0.1, 0.2)
            .unwrap();

        assert_eq!(report.backend, BackendKind::CeruneVm);
        assert_eq!(report.result.bits, 0x3fd3_3333_3333_3334);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn observes_cerune_c_scalar_f64_result() {
        let report = Runner::new()
            .run_add_scalar_f64(BackendKind::CeruneC, 0.1, 0.2)
            .unwrap();

        assert_eq!(report.backend, BackendKind::CeruneC);
        assert_eq!(report.result.bits, 0x3fd3_3333_3333_3334);
    }

    #[test]
    fn scalar_f64_observation_includes_cerune_vm() {
        let report = Runner::new().observe_add_scalar_f64("0.1", "0.2").unwrap();

        let cerune = report
            .results
            .iter()
            .find(|result| result.backend == BackendKind::CeruneVm)
            .expect("Cerune VM should be included in scalar f64 observation");

        let ScalarF64BackendStatus::Completed {
            result,
            matches_reference_bits,
        } = &cerune.status
        else {
            panic!("Cerune VM should complete scalar f64 observation");
        };

        assert_eq!(result.bits, 0x3fd3_3333_3333_3334);
        assert!(!matches_reference_bits);
    }

    #[test]
    fn scalar_observation_continues_after_backend_failure() {
        let backends = [
            (BackendKind::RustScalar, true),
            (BackendKind::CppScalar, true),
            (BackendKind::AssemblyScalar, false),
            (BackendKind::CeruneVm, true),
        ];

        let reference = F64Value::new(3.0);
        let mut executed = Vec::new();

        let results = observe_scalar_f64_backends(backends, reference, |backend| {
            executed.push(backend);

            match backend {
                BackendKind::RustScalar | BackendKind::CeruneVm => Ok(F64Value::new(3.0)),

                BackendKind::CppScalar => Err(RunnerError::Compute {
                    error: ComputeError::BackendFailure {
                        backend,
                        message: "test failure".to_owned(),
                    },
                }),

                _ => panic!("unavailable backend must not execute"),
            }
        })
        .unwrap();

        assert_eq!(results.len(), 4);

        assert!(matches!(
            &results[0].status,
            ScalarF64BackendStatus::Completed { .. }
        ));

        let ScalarF64BackendStatus::Failed { error } = &results[1].status else {
            panic!("Cpp Scalar should fail");
        };

        assert_eq!(
            error,
            &ComputeError::BackendFailure {
                backend: BackendKind::CppScalar,
                message: "test failure".to_owned(),
            }
        );

        assert!(matches!(
            &results[2].status,
            ScalarF64BackendStatus::Unavailable
        ));

        assert!(matches!(
            &results[3].status,
            ScalarF64BackendStatus::Completed { .. }
        ));

        assert_eq!(
            executed,
            vec![
                BackendKind::RustScalar,
                BackendKind::CppScalar,
                BackendKind::CeruneVm,
            ]
        );
    }

    #[test]
    fn rejects_excessive_warmup_iterations_in_runner_config() {
        let config = RunnerConfig {
            warmup_iterations: MAX_ITERATIONS + 1,
            ..RunnerConfig::default()
        };

        assert_eq!(
            validate_common_config(&config),
            Err(RunnerError::WarmupIterationsTooLarge {
                maximum: MAX_ITERATIONS,
            })
        );
    }

    #[test]
    fn rejects_excessive_measured_iterations_in_runner_config() {
        let config = RunnerConfig {
            measured_iterations: MAX_ITERATIONS + 1,
            ..RunnerConfig::default()
        };

        assert_eq!(
            validate_common_config(&config),
            Err(RunnerError::MeasuredIterationsTooLarge {
                maximum: MAX_ITERATIONS,
            })
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn scalar_f64_observation_includes_cerune_c() {
        let report = Runner::new().observe_add_scalar_f64("0.1", "0.2").unwrap();

        let cerune_c = report
            .results
            .iter()
            .find(|result| result.backend == BackendKind::CeruneC)
            .expect("Cerune C backend should be included");

        match &cerune_c.status {
            ScalarF64BackendStatus::Completed {
                result,
                matches_reference_bits,
            } => {
                assert_eq!(result.bits, 0x3fd3_3333_3333_3334);
                assert!(!matches_reference_bits);
            }
            status => panic!("unexpected Cerune C status: {status:?}"),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn observes_cerune_llvm_scalar_f64_result() {
        let report = Runner::new()
            .run_add_scalar_f64(BackendKind::CeruneLlvm, 0.1, 0.2)
            .unwrap();

        assert_eq!(report.backend, BackendKind::CeruneLlvm);
        assert_eq!(report.result.bits, 0x3fd3_3333_3333_3334);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn scalar_f64_observation_includes_cerune_llvm() {
        let report = Runner::new().observe_add_scalar_f64("0.1", "0.2").unwrap();

        let cerune = report
            .results
            .iter()
            .find(|result| result.backend == BackendKind::CeruneLlvm)
            .expect("Cerune LLVM should be included in scalar f64 observation");

        let ScalarF64BackendStatus::Completed {
            result,
            matches_reference_bits,
        } = &cerune.status
        else {
            panic!("Cerune LLVM should complete scalar f64 observation");
        };

        assert_eq!(result.bits, 0x3fd3_3333_3333_3334);
        assert!(!matches_reference_bits);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn observes_cerune_qbe_scalar_f64_backend() {
        let runner = Runner::new();

        let report = runner.observe_add_scalar_f64("0.1", "0.2").unwrap();

        let observation = report
            .results
            .iter()
            .find(|observation| observation.backend == BackendKind::CeruneQbe)
            .expect("Cerune QBE backend should be observed");

        match &observation.status {
            ScalarF64BackendStatus::Completed {
                result,
                matches_reference_bits,
            } => {
                assert_eq!(result.bits, 0x3fd3_3333_3333_3334);
                assert!(!matches_reference_bits);
            }
            ScalarF64BackendStatus::Unavailable => {
                // External QBE and a linker are optional on supported hosts.
            }
            ScalarF64BackendStatus::Failed { error } => {
                panic!("Cerune QBE observation failed: {error}");
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn observes_cerune_wat_scalar_f64_result() {
        let runner = Runner::new();

        let report = runner.observe_add_scalar_f64("0.1", "0.2").unwrap();

        let observation = report
            .results
            .iter()
            .find(|observation| observation.backend == BackendKind::CeruneWat)
            .expect("Cerune WAT backend should be observed");

        let ScalarF64BackendStatus::Completed {
            result,
            matches_reference_bits,
        } = &observation.status
        else {
            panic!("Cerune WAT backend should complete");
        };

        assert_eq!(result.bits, 0x3fd3_3333_3333_3334);
        assert!(!matches_reference_bits);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn observes_cerune_asm_scalar_f64_backend() {
        let runner = Runner::new();

        let report = runner.observe_add_scalar_f64("0.1", "0.2").unwrap();

        let observation = report
            .results
            .iter()
            .find(|observation| observation.backend == BackendKind::CeruneAsm)
            .expect("Cerune ASM backend should be observed");

        match &observation.status {
            ScalarF64BackendStatus::Completed {
                result,
                matches_reference_bits,
            } => {
                assert_eq!(result.bits, 0x3fd3_3333_3333_3334);
                assert!(!matches_reference_bits);
            }
            ScalarF64BackendStatus::Unavailable => {
                // Cerune ASM execution requires a supported native host
                // and an external compiler/linker.
            }
            ScalarF64BackendStatus::Failed { error } => {
                panic!("Cerune ASM backend failed: {error}");
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn observes_cerune_native_scalar_f64_backend() {
        let runner = Runner::new();

        let report = runner.observe_add_scalar_f64("0.1", "0.2").unwrap();

        let observation = report
            .results
            .iter()
            .find(|observation| observation.backend == BackendKind::CeruneNative)
            .expect("Cerune Native backend should be observed");

        match &observation.status {
            ScalarF64BackendStatus::Completed {
                result,
                matches_reference_bits,
            } => {
                assert_eq!(result.bits, 0x3fd3_3333_3333_3334);
                assert!(!matches_reference_bits);
            }
            ScalarF64BackendStatus::Unavailable => {
                // Cerune Native Object execution requires a supported native host
                // and the required native object adaptation/linking toolchain.
            }
            ScalarF64BackendStatus::Failed { error } => {
                panic!("Cerune Native backend failed: {error}");
            }
        }
    }
}
