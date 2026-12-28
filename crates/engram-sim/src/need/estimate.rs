use std::fmt;

/// A mean, and how far off it could be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    /// The mean.
    pub mean: f64,
    /// Half the width of the 95% interval.
    pub margin: f64,
}

impl Estimate {
    /// Estimates the mean of independent values, or returns `None` for fewer
    /// than two. The interval uses the normal distribution, so it is only right
    /// for a few dozen values or more.
    #[must_use]
    pub fn of(values: &[f64]) -> Option<Self> {
        let count = f64::from(
            u32::try_from(values.len())
                .ok()
                .filter(|count| *count > 1)?,
        );
        let mean = values.iter().sum::<f64>() / count;
        let squares: f64 = values.iter().map(|value| (value - mean).powi(2)).sum();
        let error = (squares / (count - 1.0) / count).sqrt();
        Some(Self {
            mean,
            margin: 1.96 * error,
        })
    }

    /// Whether the whole interval is above zero.
    #[must_use]
    pub fn is_gain(&self) -> bool {
        self.mean > self.margin
    }

    /// Whether the whole interval is below zero.
    #[must_use]
    pub fn is_loss(&self) -> bool {
        -self.mean > self.margin
    }
}

impl fmt::Display for Estimate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:+.2} ± {:.2}", self.mean, self.margin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_matches_a_worked_example() -> Result<(), &'static str> {
        // Mean 3, variance 2.5, error √(2.5 ÷ 5) = 0.7071, margin 1.3859.
        let estimate = Estimate::of(&[1.0, 2.0, 3.0, 4.0, 5.0]).ok_or("no estimate")?;
        assert!((estimate.mean - 3.0).abs() < 1e-12);
        assert!((estimate.margin - 1.385_929).abs() < 1e-6);
        assert!(estimate.is_gain() && !estimate.is_loss());
        Ok(())
    }

    #[test]
    fn one_value_says_nothing_about_the_error() {
        assert_eq!(Estimate::of(&[1.0]), None);
    }
}
