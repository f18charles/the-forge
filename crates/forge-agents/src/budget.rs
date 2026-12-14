use forge_protocol::{UsageBreakdown, UsageInfo};

#[derive(Debug, Clone, Copy)]
pub struct Price {
    pub input_miss: f64,
    pub input_hit: f64,
    pub output: f64,
}

/// USD per 1M tokens. Unknown models: 0/0/0 (documented as user-configurable later).
pub fn price_for(model: &str) -> Price {
    match model {
        "deepseek-flash" => Price {
            input_miss: 0.30,
            input_hit: 0.006,
            output: 1.20,
        },
        "deepseek-v4-pro" => Price {
            input_miss: 1.32,
            input_hit: 0.044,
            output: 3.96,
        },
        _ => Price {
            input_miss: 0.0,
            input_hit: 0.0,
            output: 0.0,
        },
    }
}

#[derive(Debug, Clone)]
pub struct Budget {
    pub limit_usd: f64,
    pub spent_usd: f64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub breakdown: UsageBreakdown,
}

impl Budget {
    pub fn new(limit_usd: f64) -> Self {
        Self {
            limit_usd,
            spent_usd: 0.0,
            input_tokens: 0,
            output_tokens: 0,
            breakdown: UsageBreakdown::default(),
        }
    }

    pub fn add(&mut self, model: &str, input: u64, cache_hit: u64, output: u64) -> UsageInfo {
        let p = price_for(model);
        let miss = input.saturating_sub(cache_hit);
        let cost = (miss as f64) * p.input_miss / 1_000_000.0
            + (cache_hit as f64) * p.input_hit / 1_000_000.0
            + (output as f64) * p.output / 1_000_000.0;
        self.spent_usd += cost;
        self.input_tokens += input;
        self.output_tokens += output;
        UsageInfo {
            input_tokens: self.input_tokens,
            output_tokens: self.output_tokens,
            cost_usd: self.spent_usd,
            estimated: false,
            breakdown: self.breakdown.clone(),
        }
    }

    /// Charge an estimate when the provider omitted usage.
    pub fn add_estimated(&mut self, model: &str, input: u64, output: u64) -> UsageInfo {
        let usage = self.add(model, input, 0, output);
        UsageInfo {
            estimated: true,
            ..usage
        }
    }

    pub fn usage(&self) -> UsageInfo {
        UsageInfo {
            input_tokens: self.input_tokens,
            output_tokens: self.output_tokens,
            cost_usd: self.spent_usd,
            estimated: self.breakdown.estimated,
            breakdown: self.breakdown.clone(),
        }
    }

    pub fn set_breakdown(&mut self, breakdown: UsageBreakdown) {
        self.breakdown = breakdown;
    }

    pub fn exceeded(&self) -> bool {
        self.limit_usd > 0.0 && self.spent_usd >= self.limit_usd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimated_usage_is_marked_and_charged() {
        let mut b = Budget::new(5.0);
        let u = b.add_estimated("deepseek-flash", 1000, 500);
        assert!(u.estimated);
        assert!(u.cost_usd > 0.0);
        assert_eq!(u.input_tokens, 1000);
        assert_eq!(u.output_tokens, 500);
    }

    #[test]
    fn reported_usage_is_not_marked() {
        let mut b = Budget::new(5.0);
        let u = b.add("deepseek-flash", 10, 0, 10);
        assert!(!u.estimated);
    }

    #[test]
    fn accepted_deepseek_ids_are_priced() {
        for model in ["deepseek-flash", "deepseek-v4-pro"] {
            let p = price_for(model);
            assert!(p.input_miss > 0.0, "{model} input price missing");
            assert!(p.output > 0.0, "{model} output price missing");
        }
    }
}
