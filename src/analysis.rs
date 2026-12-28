use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::analysis_error::AnalysisError;
use crate::degradation::DegradationPolicy;
use crate::evaluation::EvaluationResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyCurve {
    pub policy: DegradationPolicy,
    pub points: Vec<CurvePoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurvePoint {
    pub compression_ratio: f32,
    /// Mean F1 as a share of the mean full-text F1, not raw F1.
    pub mean_f1: f64,
    /// Standard deviation of F1, on the same scale as `mean_f1`.
    pub std_f1: f64,
    /// Raw exact-match rate, not scaled by the full-text rate.
    pub mean_em: f64,
    pub n: usize,
    /// Share of passages whose whole answer survived removal.
    pub answer_survival: f64,
}

/// Every policy, in the order results are reported.
const REPORTED_POLICIES: [DegradationPolicy; 8] = [
    DegradationPolicy::Salience,
    DegradationPolicy::Random,
    DegradationPolicy::InverseSalience,
    DegradationPolicy::WordSalience,
    DegradationPolicy::WordMeanSalience,
    DegradationPolicy::WordRandom,
    DegradationPolicy::WordCommon,
    DegradationPolicy::WordShort,
];

/// Policy pairs tested at each ratio. Pairs absent from a run are skipped.
const COMPARISONS: [(DegradationPolicy, DegradationPolicy); 11] = [
    (DegradationPolicy::Salience, DegradationPolicy::Random),
    (
        DegradationPolicy::Salience,
        DegradationPolicy::InverseSalience,
    ),
    (
        DegradationPolicy::WordSalience,
        DegradationPolicy::WordRandom,
    ),
    (DegradationPolicy::WordSalience, DegradationPolicy::Salience),
    (DegradationPolicy::WordSalience, DegradationPolicy::Random),
    (DegradationPolicy::WordRandom, DegradationPolicy::Random),
    (
        DegradationPolicy::WordMeanSalience,
        DegradationPolicy::WordSalience,
    ),
    (
        DegradationPolicy::WordSalience,
        DegradationPolicy::WordCommon,
    ),
    (
        DegradationPolicy::WordSalience,
        DegradationPolicy::WordShort,
    ),
    (DegradationPolicy::WordCommon, DegradationPolicy::WordRandom),
    (DegradationPolicy::WordShort, DegradationPolicy::WordRandom),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairedTestResult {
    pub compression_ratio: f32,
    pub policy_a: String,
    pub policy_b: String,
    pub t_statistic: f64,
    pub p_value: f64,
    pub cohens_d: f64,
    pub n: usize,
    pub significant_at_001: bool,
    pub significant_at_005: bool,
    /// Mean of a - b, in raw F1.
    pub mean_difference: f64,
    /// Half-width of the 95% confidence interval on `mean_difference`.
    pub ci95_half_width: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvexityTest {
    pub linear_r_squared: f64,
    pub linear_aic: f64,
    pub quadratic_r_squared: f64,
    pub quadratic_aic: f64,
    pub delta_aic: f64,
    pub quadratic_leading_coefficient: f64,
    pub is_convex: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnswerSurvivalAnalysis {
    pub mean_f1_survived: f64,
    pub mean_f1_not_survived: f64,
    pub n_survived: usize,
    pub n_not_survived: usize,
    pub difference: f64,
}

// --- Pure statistical functions ---

/// Computes mean and sample standard deviation of a slice.
pub fn mean_std(values: &[f64]) -> (f64, f64) {
    let n = values.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let mean = values.iter().sum::<f64>() / n as f64;
    if n == 1 {
        return (mean, 0.0);
    }
    // Sample standard deviation (n-1)
    let variance = values.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64;
    (mean, variance.sqrt())
}

/// Paired t-test on difference of paired observations.
///
/// Tests H0: mean(a - b) = 0 vs H1: mean(a - b) != 0.
pub fn paired_t_test(pairs: &[(f64, f64)]) -> Result<PairedTestResult, AnalysisError> {
    let n = pairs.len();
    if n < 2 {
        return Err(AnalysisError::InsufficientData {
            context: "paired t-test".into(),
            count: n,
            minimum: 2,
        });
    }

    let diffs: Vec<f64> = pairs.iter().map(|(a, b)| a - b).collect();
    let (mean_d, std_d) = mean_std(&diffs);
    let se = std_d / (n as f64).sqrt();

    let (t, p_value) = if se == 0.0 {
        if mean_d == 0.0 {
            (0.0, 1.0)
        } else {
            (f64::INFINITY, 0.0)
        }
    } else {
        let t = mean_d / se;
        let df = (n - 1) as f64;
        let p = approximate_t_pvalue(t.abs(), df);
        (t, p)
    };

    let cohens_d = if std_d == 0.0 { 0.0 } else { mean_d / std_d };

    Ok(PairedTestResult {
        compression_ratio: 0.0, // Set by caller
        policy_a: String::new(),
        policy_b: String::new(),
        t_statistic: t,
        p_value,
        cohens_d,
        n,
        significant_at_001: p_value < 0.01,
        significant_at_005: p_value < 0.05,
        mean_difference: mean_d,
        ci95_half_width: 1.96 * se,
    })
}

/// Approximates two-tailed p-value for t-distribution.
///
/// Uses normal approximation for df > 30, otherwise a rough
/// polynomial approximation of the Student-t CDF.
fn approximate_t_pvalue(t_abs: f64, df: f64) -> f64 {
    // Normal approximation (accurate for df > 30)
    // Phi(x) ≈ 0.5 * erfc(-x / sqrt(2))
    // p = 2 * (1 - Phi(|t|))
    let x = if df > 30.0 {
        t_abs
    } else {
        // Apply a correction for small df
        // t * (1 - 1/(4*df)) approximates the t -> z transform
        t_abs * (1.0 - 1.0 / (4.0 * df)).sqrt()
    };

    // Standard normal CDF approximation (Abramowitz & Stegun)
    let p = 0.3275911;
    let a1 = 0.254829592;
    let a2 = -0.284496736;
    let a3 = 1.421413741;
    let a4 = -1.453152027;
    let a5 = 1.061405429;

    let t_val = 1.0 / (1.0 + p * x / std::f64::consts::SQRT_2);
    let erf_approx = 1.0
        - (a1 * t_val
            + a2 * t_val.powi(2)
            + a3 * t_val.powi(3)
            + a4 * t_val.powi(4)
            + a5 * t_val.powi(5))
            * (-x * x / 2.0).exp();

    // Two-tailed p-value
    1.0 - erf_approx
}

/// Fits linear and quadratic models, compares via AIC.
pub fn fit_convexity(points: &[(f64, f64)]) -> Result<ConvexityTest, AnalysisError> {
    let n = points.len();
    if n < 3 {
        return Err(AnalysisError::InsufficientData {
            context: "convexity test".into(),
            count: n,
            minimum: 3,
        });
    }

    let nf = n as f64;

    // Linear fit: y = a*x + b
    let sum_x: f64 = points.iter().map(|(x, _)| x).sum();
    let sum_y: f64 = points.iter().map(|(_, y)| y).sum();
    let sum_xx: f64 = points.iter().map(|(x, _)| x * x).sum();
    let sum_xy: f64 = points.iter().map(|(x, y)| x * y).sum();

    let denom = nf * sum_xx - sum_x * sum_x;
    let (lin_a, lin_b) = if denom.abs() < 1e-15 {
        (0.0, sum_y / nf)
    } else {
        let a = (nf * sum_xy - sum_x * sum_y) / denom;
        let b = (sum_y - a * sum_x) / nf;
        (a, b)
    };

    let lin_rss: f64 = points
        .iter()
        .map(|(x, y)| {
            let pred = lin_a * x + lin_b;
            (y - pred).powi(2)
        })
        .sum();

    let ss_tot: f64 = {
        let mean_y = sum_y / nf;
        points.iter().map(|(_, y)| (y - mean_y).powi(2)).sum()
    };

    let lin_r2 = if ss_tot == 0.0 {
        1.0
    } else {
        1.0 - lin_rss / ss_tot
    };
    let lin_aic = nf * (lin_rss / nf).ln() + 4.0; // 2*k where k=2

    // Quadratic fit: y = a*x^2 + b*x + c
    // Solve via normal equations (3x3 system)
    let sum_x3: f64 = points.iter().map(|(x, _)| x.powi(3)).sum();
    let sum_x4: f64 = points.iter().map(|(x, _)| x.powi(4)).sum();
    let sum_x2y: f64 = points.iter().map(|(x, y)| x * x * y).sum();

    // Normal equations matrix:
    // [sum_x4  sum_x3  sum_xx] [a]   [sum_x2y]
    // [sum_x3  sum_xx  sum_x ] [b] = [sum_xy ]
    // [sum_xx  sum_x   n     ] [c]   [sum_y  ]
    let (quad_a, quad_b, quad_c) = solve_3x3(
        &[
            [sum_x4, sum_x3, sum_xx],
            [sum_x3, sum_xx, sum_x],
            [sum_xx, sum_x, nf],
        ],
        &[sum_x2y, sum_xy, sum_y],
    );

    let quad_rss: f64 = points
        .iter()
        .map(|(x, y)| {
            let pred = quad_a * x * x + quad_b * x + quad_c;
            (y - pred).powi(2)
        })
        .sum();

    let quad_r2 = if ss_tot == 0.0 {
        1.0
    } else {
        1.0 - quad_rss / ss_tot
    };
    let quad_aic = nf * (quad_rss / nf).ln() + 6.0; // 2*k where k=3

    let delta_aic = lin_aic - quad_aic; // Positive = quadratic is better

    Ok(ConvexityTest {
        linear_r_squared: lin_r2,
        linear_aic: lin_aic,
        quadratic_r_squared: quad_r2,
        quadratic_aic: quad_aic,
        delta_aic,
        quadratic_leading_coefficient: quad_a,
        is_convex: delta_aic > 10.0 && quad_a < 0.0,
    })
}

/// Solves a 3x3 linear system Ax = b using Cramer's rule.
/// `matrix` is row-major: [[a11,a12,a13],[a21,a22,a23],[a31,a32,a33]]
fn solve_3x3(matrix: &[[f64; 3]; 3], rhs: &[f64; 3]) -> (f64, f64, f64) {
    let a = matrix;
    let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);

    if det.abs() < 1e-15 {
        return (0.0, 0.0, rhs[2] / a[2][2].max(1.0));
    }

    let det_x = rhs[0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (rhs[1] * a[2][2] - a[1][2] * rhs[2])
        + a[0][2] * (rhs[1] * a[2][1] - a[1][1] * rhs[2]);
    let det_y = a[0][0] * (rhs[1] * a[2][2] - a[1][2] * rhs[2])
        - rhs[0] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * rhs[2] - rhs[1] * a[2][0]);
    let det_z = a[0][0] * (a[1][1] * rhs[2] - rhs[1] * a[2][1])
        - a[0][1] * (a[1][0] * rhs[2] - rhs[1] * a[2][0])
        + rhs[0] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);

    (det_x / det, det_y / det, det_z / det)
}

/// Groups evaluation results by policy and compression ratio.
pub fn aggregate_by_policy_and_ratio(
    evaluations: &[EvaluationResult],
    baseline_f1: f64,
) -> Vec<PolicyCurve> {
    let mut grouped: HashMap<(DegradationPolicy, u32), Vec<f64>> = HashMap::new();
    let mut em_grouped: HashMap<(DegradationPolicy, u32), Vec<f64>> = HashMap::new();
    let mut survived: HashMap<(DegradationPolicy, u32), usize> = HashMap::new();

    for eval in evaluations {
        let Some(ratio) = eval.compression_ratio else {
            continue; // Skip baselines
        };

        // For random policy, we'll average across seeds per passage later
        // For now, just collect all F1 values
        let key = (eval.policy, (ratio.as_f32() * 1000.0) as u32);
        grouped.entry(key).or_default().push(eval.f1.as_f64());
        *survived.entry(key).or_default() += usize::from(eval.answer_tokens_survived);
        em_grouped
            .entry(key)
            .or_default()
            .push(if eval.exact_match.is_match() {
                1.0
            } else {
                0.0
            });
    }

    REPORTED_POLICIES
        .iter()
        .map(|&policy| {
            let mut points: Vec<CurvePoint> = grouped
                .iter()
                .filter(|((p, _), _)| *p == policy)
                .map(|((_, ratio_key), f1_values)| {
                    let (mean_f1, std_f1) = mean_std(f1_values);
                    let em_values = em_grouped
                        .get(&(policy, *ratio_key))
                        .map(|v| v.as_slice())
                        .unwrap_or(&[]);
                    let (mean_em, _) = mean_std(em_values);

                    CurvePoint {
                        compression_ratio: *ratio_key as f32 / 1000.0,
                        mean_f1: if baseline_f1 > 0.0 {
                            mean_f1 / baseline_f1
                        } else {
                            mean_f1
                        },
                        std_f1: if baseline_f1 > 0.0 {
                            std_f1 / baseline_f1
                        } else {
                            std_f1
                        },
                        mean_em,
                        n: f1_values.len(),
                        answer_survival: survived
                            .get(&(policy, *ratio_key))
                            .map_or(0.0, |&count| count as f64 / f1_values.len() as f64),
                    }
                })
                .collect();

            points.sort_by(|a, b| a.compression_ratio.total_cmp(&b.compression_ratio));

            PolicyCurve { policy, points }
        })
        .filter(|curve| !curve.points.is_empty())
        .collect()
}

/// Computes baseline performance from undegraded evaluations.
pub fn compute_baseline(evaluations: &[EvaluationResult]) -> (f64, f64) {
    let baselines: Vec<&EvaluationResult> = evaluations
        .iter()
        .filter(|e| e.compression_ratio.is_none())
        .collect();

    if baselines.is_empty() {
        return (0.0, 0.0);
    }

    let f1s: Vec<f64> = baselines.iter().map(|e| e.f1.as_f64()).collect();
    let ems: Vec<f64> = baselines
        .iter()
        .map(|e| if e.exact_match.is_match() { 1.0 } else { 0.0 })
        .collect();

    let (mean_f1, _) = mean_std(&f1s);
    let (mean_em, _) = mean_std(&ems);
    (mean_f1, mean_em)
}

/// Splits salience results by answer_tokens_survived and compares F1.
pub fn answer_survival_analysis(evaluations: &[EvaluationResult]) -> AnswerSurvivalAnalysis {
    let salience_evals: Vec<&EvaluationResult> = evaluations
        .iter()
        .filter(|e| e.policy == DegradationPolicy::Salience && e.compression_ratio.is_some())
        .collect();

    let survived: Vec<f64> = salience_evals
        .iter()
        .filter(|e| e.answer_tokens_survived)
        .map(|e| e.f1.as_f64())
        .collect();

    let not_survived: Vec<f64> = salience_evals
        .iter()
        .filter(|e| !e.answer_tokens_survived)
        .map(|e| e.f1.as_f64())
        .collect();

    let (mean_survived, _) = mean_std(&survived);
    let (mean_not_survived, _) = mean_std(&not_survived);

    AnswerSurvivalAnalysis {
        mean_f1_survived: mean_survived,
        mean_f1_not_survived: mean_not_survived,
        n_survived: survived.len(),
        n_not_survived: not_survived.len(),
        difference: mean_survived - mean_not_survived,
    }
}

/// Runs paired t-tests comparing salience vs random and salience vs inverse
/// at each compression ratio.
///
/// For the random policy, each passage's F1 is the mean across its random seeds.
/// Pairs are matched by passage ID so the test is paired per-passage.
pub fn run_paired_tests(
    evaluations: &[EvaluationResult],
) -> Result<Vec<PairedTestResult>, AnalysisError> {
    // Group by (passage_id, policy, compression_ratio_key) -> Vec<f64>
    let mut by_passage: HashMap<(String, DegradationPolicy, u32), Vec<f64>> = HashMap::new();

    for eval in evaluations {
        let Some(ratio) = eval.compression_ratio else {
            continue;
        };
        let key = (
            eval.passage_id.to_string(),
            eval.policy,
            (ratio.as_f32() * 1000.0) as u32,
        );
        by_passage.entry(key).or_default().push(eval.f1.as_f64());
    }

    // For each passage+ratio, compute mean F1 per policy (averaging random seeds)
    let mut passage_means: HashMap<(String, u32), HashMap<DegradationPolicy, f64>> = HashMap::new();

    for ((pid, policy, rkey), f1s) in &by_passage {
        let mean = f1s.iter().sum::<f64>() / f1s.len() as f64;
        passage_means
            .entry((pid.clone(), *rkey))
            .or_default()
            .insert(*policy, mean);
    }

    // Collect unique ratio keys
    let mut ratio_keys: Vec<u32> = passage_means.keys().map(|(_, rk)| *rk).collect();
    ratio_keys.sort();
    ratio_keys.dedup();

    let mut results = Vec::new();

    for &rkey in &ratio_keys {
        for (policy_a, policy_b) in COMPARISONS {
            let pairs: Vec<(f64, f64)> = passage_means
                .iter()
                .filter(|((_, rk), _)| *rk == rkey)
                .filter_map(|((_, _), policies)| {
                    let a = policies.get(&policy_a)?;
                    let b = policies.get(&policy_b)?;
                    Some((*a, *b))
                })
                .collect();

            if pairs.len() < 2 {
                continue;
            }

            let mut test = paired_t_test(&pairs)?;
            test.compression_ratio = rkey as f32 / 1000.0;
            test.policy_a = format!("{policy_a:?}");
            test.policy_b = format!("{policy_b:?}");
            results.push(test);
        }
    }

    Ok(results)
}

// --- CSV output ---

pub fn write_curves_csv(curves: &[PolicyCurve], path: &Path) -> Result<(), AnalysisError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| AnalysisError::Io {
            path: parent.to_path_buf(),
            kind: e.kind(),
            message: e.to_string(),
        })?;
    }

    let mut wtr = csv::Writer::from_path(path).map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: std::io::ErrorKind::Other,
        message: e.to_string(),
    })?;

    wtr.write_record([
        "policy",
        "compression_ratio",
        "mean_f1",
        "std_f1",
        "mean_em",
        "n",
        "answer_survival",
    ])
    .map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: std::io::ErrorKind::Other,
        message: e.to_string(),
    })?;

    for curve in curves {
        for point in &curve.points {
            wtr.write_record([
                &format!("{:?}", curve.policy),
                &format!("{:.2}", point.compression_ratio),
                &format!("{:.4}", point.mean_f1),
                &format!("{:.4}", point.std_f1),
                &format!("{:.4}", point.mean_em),
                &point.n.to_string(),
                &format!("{:.4}", point.answer_survival),
            ])
            .map_err(|e| AnalysisError::Io {
                path: path.to_path_buf(),
                kind: std::io::ErrorKind::Other,
                message: e.to_string(),
            })?;
        }
    }

    wtr.flush().map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    Ok(())
}

pub fn write_tests_csv(tests: &[PairedTestResult], path: &Path) -> Result<(), AnalysisError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| AnalysisError::Io {
            path: parent.to_path_buf(),
            kind: e.kind(),
            message: e.to_string(),
        })?;
    }

    let mut wtr = csv::Writer::from_path(path).map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: std::io::ErrorKind::Other,
        message: e.to_string(),
    })?;

    wtr.write_record([
        "compression_ratio",
        "policy_a",
        "policy_b",
        "t_statistic",
        "p_value",
        "cohens_d",
        "n",
        "significant_001",
        "significant_005",
        "mean_difference",
        "ci95_half_width",
    ])
    .map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: std::io::ErrorKind::Other,
        message: e.to_string(),
    })?;

    for test in tests {
        wtr.write_record([
            &format!("{:.2}", test.compression_ratio),
            &test.policy_a,
            &test.policy_b,
            &format!("{:.4}", test.t_statistic),
            &format!("{:.6}", test.p_value),
            &format!("{:.4}", test.cohens_d),
            &test.n.to_string(),
            &test.significant_at_001.to_string(),
            &test.significant_at_005.to_string(),
            &format!("{:.4}", test.mean_difference),
            &format!("{:.4}", test.ci95_half_width),
        ])
        .map_err(|e| AnalysisError::Io {
            path: path.to_path_buf(),
            kind: std::io::ErrorKind::Other,
            message: e.to_string(),
        })?;
    }

    wtr.flush().map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    Ok(())
}

pub fn write_summary(
    baseline: (f64, f64),
    curves: &[PolicyCurve],
    tests: &[PairedTestResult],
    convexity: &[(DegradationPolicy, ConvexityTest)],
    survival: &AnswerSurvivalAnalysis,
    path: &Path,
) -> Result<(), AnalysisError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| AnalysisError::Io {
            path: parent.to_path_buf(),
            kind: e.kind(),
            message: e.to_string(),
        })?;
    }

    let mut f = fs::File::create(path).map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    writeln!(f, "Engram Experiment 1: Summary Report").map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;
    writeln!(f, "====================================\n").map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;
    writeln!(f, "Baseline F1: {:.4}", baseline.0).map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;
    writeln!(f, "Baseline EM: {:.4}\n", baseline.1).map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    for curve in curves {
        writeln!(f, "{:?} Policy:", curve.policy).map_err(|e| AnalysisError::Io {
            path: path.to_path_buf(),
            kind: e.kind(),
            message: e.to_string(),
        })?;
        for pt in &curve.points {
            writeln!(
                f,
                "  {:.0}% removed: F1 share of full text={:.4} (std={:.4}), EM={:.4}, n={}, answer survived={:.1}%",
                pt.compression_ratio * 100.0,
                pt.mean_f1,
                pt.std_f1,
                pt.mean_em,
                pt.n,
                pt.answer_survival * 100.0
            )
            .map_err(|e| AnalysisError::Io {
                path: path.to_path_buf(),
                kind: e.kind(),
                message: e.to_string(),
            })?;
        }
        writeln!(f).map_err(|e| AnalysisError::Io {
            path: path.to_path_buf(),
            kind: e.kind(),
            message: e.to_string(),
        })?;
    }

    writeln!(f, "Paired t-tests:").map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;
    for test in tests {
        writeln!(
            f,
            "  {:.0}% {} vs {}: diff={:+.4} ±{:.4}, t={:.3}, p={:.6}, d={:.3} {}",
            test.compression_ratio * 100.0,
            test.policy_a,
            test.policy_b,
            test.mean_difference,
            test.ci95_half_width,
            test.t_statistic,
            test.p_value,
            test.cohens_d,
            if test.significant_at_001 {
                "***"
            } else if test.significant_at_005 {
                "*"
            } else {
                ""
            }
        )
        .map_err(|e| AnalysisError::Io {
            path: path.to_path_buf(),
            kind: e.kind(),
            message: e.to_string(),
        })?;
    }

    for (policy, test) in convexity {
        write!(
            f,
            "\nConvexity test ({policy:?}):\n  \
             Linear R2={:.4}, AIC={:.2}\n  \
             Quadratic R2={:.4}, AIC={:.2}, leading coeff={:.4}\n  \
             ΔAIC={:.2}, convex={}\n",
            test.linear_r_squared,
            test.linear_aic,
            test.quadratic_r_squared,
            test.quadratic_aic,
            test.quadratic_leading_coefficient,
            test.delta_aic,
            test.is_convex
        )
        .map_err(|e| AnalysisError::Io {
            path: path.to_path_buf(),
            kind: e.kind(),
            message: e.to_string(),
        })?;
    }

    writeln!(f, "\nAnswer survival analysis:").map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;
    writeln!(
        f,
        "  Survived: F1={:.4} (n={})",
        survival.mean_f1_survived, survival.n_survived
    )
    .map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;
    writeln!(
        f,
        "  Not survived: F1={:.4} (n={})",
        survival.mean_f1_not_survived, survival.n_not_survived
    )
    .map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;
    writeln!(f, "  Difference: {:.4}", survival.difference).map_err(|e| AnalysisError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mean_std_known_values() {
        let (m, s) = mean_std(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]);
        assert!((m - 5.0).abs() < 1e-10);
        // Sample std dev of these values ≈ 2.138
        assert!((s - 2.138).abs() < 0.01);
    }

    #[test]
    fn mean_std_empty() {
        let (m, s) = mean_std(&[]);
        assert_eq!(m, 0.0);
        assert_eq!(s, 0.0);
    }

    #[test]
    fn mean_std_single() {
        let (m, s) = mean_std(&[5.0]);
        assert_eq!(m, 5.0);
        assert_eq!(s, 0.0);
    }

    #[test]
    fn paired_t_test_identical_pairs() {
        let pairs: Vec<(f64, f64)> = (0..100).map(|_| (0.8, 0.8)).collect();
        let result = paired_t_test(&pairs).unwrap_or_else(|e| panic!("{e}"));
        assert!((result.t_statistic).abs() < 1e-10);
    }

    #[test]
    fn paired_t_test_large_effect() {
        let pairs: Vec<(f64, f64)> = (0..100).map(|_| (0.9, 0.5)).collect();
        let result = paired_t_test(&pairs).unwrap_or_else(|e| panic!("{e}"));
        assert!(result.p_value < 0.001);
        assert!(result.cohens_d > 0.0);
    }

    #[test]
    fn paired_t_test_insufficient_data() {
        let result = paired_t_test(&[(1.0, 2.0)]);
        assert!(matches!(
            result,
            Err(AnalysisError::InsufficientData { .. })
        ));
    }

    #[test]
    fn convexity_detects_linear() {
        let points: Vec<(f64, f64)> = vec![
            (0.0, 1.0),
            (0.25, 0.75),
            (0.5, 0.5),
            (0.75, 0.25),
            (1.0, 0.0),
        ];
        let result = fit_convexity(&points).unwrap_or_else(|e| panic!("{e}"));
        assert!(!result.is_convex);
    }

    #[test]
    fn convexity_detects_convex() {
        let points: Vec<(f64, f64)> = vec![
            (0.0, 1.0),
            (0.25, 0.98),
            (0.5, 0.90),
            (0.75, 0.60),
            (1.0, 0.10),
        ];
        let result = fit_convexity(&points).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            result.quadratic_leading_coefficient < 0.0,
            "Leading coefficient should be negative for concave-down"
        );
    }

    #[test]
    fn convexity_insufficient_data() {
        let result = fit_convexity(&[(0.0, 1.0), (1.0, 0.0)]);
        assert!(matches!(
            result,
            Err(AnalysisError::InsufficientData { .. })
        ));
    }
}
