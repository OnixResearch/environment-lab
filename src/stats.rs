//! Pure-Rust exact paired statistical tests matching RSI Lab's campaign governance
//! (`editgate/campaign_stats.py`): exact McNemar / one-sided paired binomial,
//! exact within-cohort stratified convolution, and exact cohort sign-flip permutation.

use std::collections::BTreeMap;

use crate::json::JsonValue;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PairedCounts {
    pub planned: usize,
    pub both_pass: usize,
    pub candidate_only_win: usize,
    pub baseline_only_win: usize,
    pub both_fail: usize,
}

impl PairedCounts {
    pub fn record(&mut self, candidate_ok: bool, baseline_ok: bool) {
        self.planned += 1;
        match (candidate_ok, baseline_ok) {
            (true, true) => self.both_pass += 1,
            (true, false) => self.candidate_only_win += 1,
            (false, true) => self.baseline_only_win += 1,
            (false, false) => self.both_fail += 1,
        }
    }

    pub fn discordant(&self) -> usize {
        self.candidate_only_win + self.baseline_only_win
    }

    pub fn net_gains(&self) -> i64 {
        self.candidate_only_win as i64 - self.baseline_only_win as i64
    }

    pub fn candidate_accepted(&self) -> usize {
        self.both_pass + self.candidate_only_win
    }

    pub fn baseline_accepted(&self) -> usize {
        self.both_pass + self.baseline_only_win
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CohortPairedSummary {
    pub cohort_index: usize,
    pub cohort_seed: u64,
    pub counts: PairedCounts,
}

impl CohortPairedSummary {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "cohort_index".into(),
            JsonValue::Uint(self.cohort_index as u64),
        );
        map.insert("cohort_seed".into(), JsonValue::Uint(self.cohort_seed));
        map.insert(
            "planned".into(),
            JsonValue::Uint(self.counts.planned as u64),
        );
        map.insert(
            "both_pass".into(),
            JsonValue::Uint(self.counts.both_pass as u64),
        );
        map.insert(
            "candidate_only_win".into(),
            JsonValue::Uint(self.counts.candidate_only_win as u64),
        );
        map.insert(
            "baseline_only_win".into(),
            JsonValue::Uint(self.counts.baseline_only_win as u64),
        );
        map.insert(
            "both_fail".into(),
            JsonValue::Uint(self.counts.both_fail as u64),
        );
        map.insert("net_gains".into(), JsonValue::Int(self.counts.net_gains()));
        JsonValue::Object(map)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PairedTestResult {
    pub comparison: String,
    pub counts: PairedCounts,
    pub discordant: usize,
    pub net_gains: i64,
    pub candidate_accepted: usize,
    pub baseline_accepted: usize,
    pub candidate_rate: f64,
    pub baseline_rate: f64,
    pub p_one_sided: f64,
    pub p_two_sided: f64,
    pub stratified_exact_p_one_sided: f64,
    pub cohort_sign_flip_p_one_sided: f64,
    pub num_cohorts: usize,
    pub discordant_cohorts: usize,
    pub positive_cohorts: usize,
    pub negative_cohorts: usize,
    pub cohorts: Vec<CohortPairedSummary>,
}

impl PairedTestResult {
    pub fn to_json(&self) -> JsonValue {
        let mut map = BTreeMap::new();
        map.insert(
            "comparison".into(),
            JsonValue::String(self.comparison.clone()),
        );
        map.insert(
            "planned".into(),
            JsonValue::Uint(self.counts.planned as u64),
        );
        map.insert(
            "both_pass".into(),
            JsonValue::Uint(self.counts.both_pass as u64),
        );
        map.insert(
            "candidate_only_win".into(),
            JsonValue::Uint(self.counts.candidate_only_win as u64),
        );
        map.insert(
            "baseline_only_win".into(),
            JsonValue::Uint(self.counts.baseline_only_win as u64),
        );
        map.insert(
            "both_fail".into(),
            JsonValue::Uint(self.counts.both_fail as u64),
        );
        map.insert("discordant".into(), JsonValue::Uint(self.discordant as u64));
        map.insert("net_gains".into(), JsonValue::Int(self.net_gains));
        map.insert(
            "candidate_accepted".into(),
            JsonValue::Uint(self.candidate_accepted as u64),
        );
        map.insert(
            "baseline_accepted".into(),
            JsonValue::Uint(self.baseline_accepted as u64),
        );
        map.insert(
            "candidate_rate".into(),
            JsonValue::Float(self.candidate_rate),
        );
        map.insert("baseline_rate".into(), JsonValue::Float(self.baseline_rate));
        map.insert("p_one_sided".into(), JsonValue::Float(self.p_one_sided));
        map.insert("p_two_sided".into(), JsonValue::Float(self.p_two_sided));
        map.insert(
            "stratified_exact_p_one_sided".into(),
            JsonValue::Float(self.stratified_exact_p_one_sided),
        );
        map.insert(
            "cohort_sign_flip_p_one_sided".into(),
            JsonValue::Float(self.cohort_sign_flip_p_one_sided),
        );
        map.insert(
            "num_cohorts".into(),
            JsonValue::Uint(self.num_cohorts as u64),
        );
        map.insert(
            "discordant_cohorts".into(),
            JsonValue::Uint(self.discordant_cohorts as u64),
        );
        map.insert(
            "positive_cohorts".into(),
            JsonValue::Uint(self.positive_cohorts as u64),
        );
        map.insert(
            "negative_cohorts".into(),
            JsonValue::Uint(self.negative_cohorts as u64),
        );
        map.insert(
            "cohorts".into(),
            JsonValue::Array(
                self.cohorts
                    .iter()
                    .map(CohortPairedSummary::to_json)
                    .collect(),
            ),
        );
        JsonValue::Object(map)
    }
}

/// Exact overflow-free PMF of `Binomial(n, 0.5)` via Pascal-triangle recurrence
/// scaled by `0.5` at every step (exact to IEEE-754 double precision without overflow).
pub fn binom_pmf_half(n: usize) -> Vec<f64> {
    let mut dp = vec![0.0f64; n + 1];
    dp[0] = 1.0;
    for step in 1..=n {
        for k in (1..=step).rev() {
            dp[k] = 0.5 * (dp[k - 1] + dp[k]);
        }
        dp[0] *= 0.5;
    }
    dp
}

/// Exact one-sided upper tail `P(Binomial(n, 0.5) >= k)`.
pub fn binom_upper_tail_half(k: usize, n: usize) -> f64 {
    if n == 0 || k == 0 {
        return 1.0;
    }
    if k > n {
        return 0.0;
    }
    let pmf = binom_pmf_half(n);
    pmf[k..=n].iter().sum::<f64>().clamp(0.0, 1.0)
}

/// Exact within-cohort convolution of independent `Binomial(d_c, 0.5)` distributions
/// across cohorts, returning `(p_one_sided, p_two_sided)`.
pub fn stratified_exact_convolution(cohort_discordants: &[(usize, usize)]) -> (f64, f64) {
    let total_gains: usize = cohort_discordants.iter().map(|(g, _)| *g).sum();
    let total_losses: usize = cohort_discordants.iter().map(|(_, l)| *l).sum();
    let total_disc = total_gains + total_losses;
    if total_disc == 0 {
        return (1.0, 1.0);
    }
    let mut dist = vec![1.0f64];
    for &(g, l) in cohort_discordants {
        let d_c = g + l;
        if d_c == 0 {
            continue;
        }
        let pmf_c = binom_pmf_half(d_c);
        let mut next = vec![0.0f64; dist.len() + d_c];
        for (i, &a) in dist.iter().enumerate() {
            if a == 0.0 {
                continue;
            }
            for (j, &b) in pmf_c.iter().enumerate() {
                next[i + j] += a * b;
            }
        }
        dist = next;
    }
    let upper: f64 = dist[total_gains..=total_disc]
        .iter()
        .sum::<f64>()
        .clamp(0.0, 1.0);
    let lower: f64 = dist[0..=total_gains].iter().sum::<f64>().clamp(0.0, 1.0);
    let two_sided = (2.0 * upper.min(lower)).clamp(0.0, 1.0);
    (upper, two_sided)
}

/// Exact one-sided cohort-level sign-flip permutation p-value over `+/-(g_c - l_c)`.
pub fn cohort_sign_flip_p_one_sided(cohort_discordants: &[(usize, usize)]) -> f64 {
    let nets: Vec<i64> = cohort_discordants
        .iter()
        .map(|&(g, l)| g as i64 - l as i64)
        .filter(|&d| d != 0)
        .collect();
    if nets.is_empty() {
        return 1.0;
    }
    let obs: i64 = nets.iter().sum();
    let mut counts: BTreeMap<i64, u128> = BTreeMap::new();
    counts.insert(0, 1);
    for d in &nets {
        let mag = d.abs();
        let mut next: BTreeMap<i64, u128> = BTreeMap::new();
        for (&s, &c) in &counts {
            *next.entry(s + mag).or_insert(0) += c;
            *next.entry(s - mag).or_insert(0) += c;
        }
        counts = next;
    }
    let tail: u128 = counts
        .iter()
        .filter(|(&s, _)| s >= obs)
        .map(|(_, &c)| c)
        .sum();
    let denom = 2.0f64.powi(nets.len() as i32);
    ((tail as f64) / denom).clamp(0.0, 1.0)
}

pub fn evaluate_paired_cohorts(
    comparison: &str,
    cohorts: Vec<CohortPairedSummary>,
) -> PairedTestResult {
    let mut total = PairedCounts::default();
    let mut pairs = Vec::with_capacity(cohorts.len());
    let mut discordant_cohorts = 0;
    let mut positive_cohorts = 0;
    let mut negative_cohorts = 0;

    for c in &cohorts {
        total.planned += c.counts.planned;
        total.both_pass += c.counts.both_pass;
        total.candidate_only_win += c.counts.candidate_only_win;
        total.baseline_only_win += c.counts.baseline_only_win;
        total.both_fail += c.counts.both_fail;
        let g = c.counts.candidate_only_win;
        let l = c.counts.baseline_only_win;
        pairs.push((g, l));
        if g + l > 0 {
            discordant_cohorts += 1;
        }
        match g.cmp(&l) {
            std::cmp::Ordering::Greater => positive_cohorts += 1,
            std::cmp::Ordering::Less => negative_cohorts += 1,
            std::cmp::Ordering::Equal => {}
        }
    }

    let discordant = total.discordant();
    let net_gains = total.net_gains();
    let candidate_accepted = total.candidate_accepted();
    let baseline_accepted = total.baseline_accepted();
    let candidate_rate = if total.planned > 0 {
        candidate_accepted as f64 / total.planned as f64
    } else {
        0.0
    };
    let baseline_rate = if total.planned > 0 {
        baseline_accepted as f64 / total.planned as f64
    } else {
        0.0
    };

    let (p_one_sided, p_two_sided) = if discordant == 0 {
        (1.0, 1.0)
    } else {
        let upper = binom_upper_tail_half(total.candidate_only_win, discordant);
        let lower = binom_upper_tail_half(total.baseline_only_win, discordant);
        (upper, (2.0 * upper.min(lower)).clamp(0.0, 1.0))
    };
    let (stratified_exact_p_one_sided, _) = stratified_exact_convolution(&pairs);
    let cohort_sign_flip_p_one_sided = cohort_sign_flip_p_one_sided(&pairs);

    PairedTestResult {
        comparison: comparison.into(),
        counts: total,
        discordant,
        net_gains,
        candidate_accepted,
        baseline_accepted,
        candidate_rate,
        baseline_rate,
        p_one_sided,
        p_two_sided,
        stratified_exact_p_one_sided,
        cohort_sign_flip_p_one_sided,
        num_cohorts: cohorts.len(),
        discordant_cohorts,
        positive_cohorts,
        negative_cohorts,
        cohorts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_paired_p_values_match_closed_form_and_zero_discordant_edge_case() {
        assert_eq!(binom_upper_tail_half(0, 0), 1.0);
        // Binomial(4, 0.5): P(X >= 4) = 1/16 = 0.0625
        assert!((binom_upper_tail_half(4, 4) - 0.0625).abs() < 1e-12);
        // Binomial(10, 0.5): P(X >= 9) = (10 + 1) / 1024 = 11 / 1024
        assert!((binom_upper_tail_half(9, 10) - (11.0 / 1024.0)).abs() < 1e-12);

        let cohorts = vec![(3, 0), (2, 1), (4, 0), (1, 0)];
        let (strat_p, two_p) = stratified_exact_convolution(&cohorts);
        let pooled_p = binom_upper_tail_half(10, 11);
        assert!((strat_p - pooled_p).abs() < 1e-12);
        assert!((two_p - 2.0 * pooled_p).abs() < 1e-12);
        // 4 positive cohorts out of 4 -> 1/16 = 0.0625
        assert!((cohort_sign_flip_p_one_sided(&cohorts) - 0.0625).abs() < 1e-12);

        // Large n=192 does not overflow or produce NaN
        let p_large = binom_upper_tail_half(140, 192);
        assert!(p_large.is_finite() && p_large > 0.0 && p_large < 1e-9);
    }
}
