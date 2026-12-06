use super::*;

#[derive(Deserialize)]
struct SpeedRates {
    base: [f64; 4],
    priority: Option<[f64; 4]>,
    ultrafast: Option<[f64; 4]>,
}

impl SpeedRates {
    fn for_speed(&self, speed: Speed) -> Option<[f64; 4]> {
        match speed {
            Speed::Standard => Some(self.base),
            Speed::Priority => self.priority,
            Speed::Ultrafast => self.ultrafast,
        }
    }
}

#[derive(Deserialize)]
struct ModelRate {
    #[serde(flatten)]
    base: SpeedRates,
    #[serde(default)]
    context: Vec<(u64, SpeedRates)>,
}

impl ModelRate {
    fn rates_at(&self, input: u64, speed: Speed) -> (Option<u64>, Speed, [f64; 4]) {
        let tier = self
            .context
            .iter()
            .find(|(threshold, _)| input > *threshold);
        if let Some((threshold, rates)) = tier
            && let Some(rates) = rates.for_speed(speed)
        {
            return (Some(*threshold), speed, rates);
        }
        if let Some(rates) = self.base.for_speed(speed) {
            return (None, speed, rates);
        }
        tier.map_or(
            (None, Speed::Standard, self.base.base),
            |(threshold, rates)| (Some(*threshold), Speed::Standard, rates.base),
        )
    }
}

pub struct Pricing(HashMap<String, ModelRate>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PriceOrigin<'a> {
    Reported,
    AgentEstimate,
    Catalog {
        key: &'a str,
        above_input: Option<u64>,
        speed: Speed,
    },
    Unpriced,
}

pub(super) struct Priced<'a> {
    pub(super) totals: Totals,
    pub(super) origin: PriceOrigin<'a>,
    pub(super) rates: Option<[f64; 4]>,
    pub(super) charges: Option<[f64; 4]>,
}

impl Pricing {
    pub fn bundled() -> Self {
        Self(
            serde_json::from_str(include_str!("../../assets/rates.json"))
                .expect("invalid bundled pricing catalog"),
        )
    }

    fn lookup(&self, key: &str) -> Option<(&str, &ModelRate)> {
        let key = key.split('[').next()?.trim();
        let model = key.rsplit('/').next()?;
        if matches!(
            model,
            "" | "<synthetic>" | "synthetic" | "opus" | "sonnet" | "haiku" | "fable"
        ) {
            return None;
        }
        self.0
            .get_key_value(key)
            .or_else(|| match key {
                "z-ai/glm-5.2" => self.0.get_key_value("zai/glm-5.2"),
                "minimaxai/minimax-m3" => self.0.get_key_value("minimax/minimax-m3"),
                // Reference prices from the catalog, not necessarily the provider's invoice.
                "tokenharbor/glm-5.3-flash" => self.0.get_key_value("opencode_go/glm-5.3-flash"),
                "deepseek-ai/deepseek-v4-pro-0813" => self
                    .0
                    .get_key_value("deepinfra/deepseek-ai/deepseek-v4-pro-0813"),
                "deepseek-ai/deepseek-v4-flash-0731" => self
                    .0
                    .get_key_value("deepinfra/deepseek-ai/deepseek-v4-flash-0731"),
                "deepseek-ai/deepseek-v4.1-flash" => self
                    .0
                    .get_key_value("deepinfra/deepseek-ai/deepseek-v4.1-flash"),
                "moonshotai/kimi-k3" => self.0.get_key_value("deepinfra/moonshotai/kimi-k3"),
                "gpt-oss-120b" => self.0.get_key_value("deepinfra/openai/gpt-oss-120b"),
                _ => None,
            })
            .or_else(|| self.0.get_key_value(model))
            .map(|(key, rate)| (key.as_str(), rate))
    }

    fn record_rate(&self, record: &Record) -> Option<(&str, &ModelRate)> {
        let key = record.model.trim().to_ascii_lowercase();
        if record.agent == Agent::Antigravity || key.starts_with("antigravity-acp/") {
            let model = key.rsplit('/').next()?;
            if let Some(rate) = self.lookup(&antigravity_rate_model(model)) {
                return Some(rate);
            }
        }
        self.lookup(&key).or_else(|| {
            // Other imports may include a model-effort suffix in their identifier too.
            let base = [
                "-extra-low",
                "-high",
                "-medium",
                "-low",
                "-tiered",
                "-orchestrator",
            ]
            .into_iter()
            .find_map(|suffix| key.strip_suffix(suffix))?;
            self.lookup(base)
        })
    }

    pub(super) fn price(&self, record: &Record) -> Priced<'_> {
        let tokens = record.tokens;
        // Hermes reports aggregate usage, so its total does not establish the prompt size per call.
        let input = if record.agent == Agent::Hermes {
            0
        } else {
            tokens.input + tokens.read + tokens.write
        };
        let applied = self
            .record_rate(record)
            .map(|(key, rate)| (key, rate.rates_at(input, record.speed)));
        let (origin, dollars, rates, charges) = if let Some(dollars) = record.reported {
            (PriceOrigin::Reported, dollars, None, record.reported_parts)
        } else if let Some(dollars) = record.estimated {
            (PriceOrigin::AgentEstimate, dollars, None, None)
        } else if let Some((key, (above_input, speed, rates))) = applied {
            let counts = [tokens.input, tokens.output, tokens.read, tokens.write];
            let mut charges = rates;
            for (charge, count) in charges.iter_mut().zip(counts) {
                *charge *= count as f64;
            }
            (
                PriceOrigin::Catalog {
                    key,
                    above_input,
                    speed,
                },
                charges.iter().sum(),
                Some(rates),
                Some(charges),
            )
        } else {
            (PriceOrigin::Unpriced, 0.0, None, None)
        };
        Priced {
            totals: Totals {
                tokens,
                dollars,
                saved: applied.map_or(0.0, |(_, (_, _, rate))| {
                    tokens.read as f64 * (rate[0] - rate[2])
                }),
                savings_count: u64::from(applied.is_some() && tokens.read > 0),
                reported: u64::from(origin == PriceOrigin::Reported),
                estimated: u64::from(matches!(
                    origin,
                    PriceOrigin::AgentEstimate | PriceOrigin::Catalog { .. }
                )),
                unpriced: u64::from(origin == PriceOrigin::Unpriced),
            },
            origin,
            rates,
            charges,
        }
    }
}

fn antigravity_rate_model(model: &str) -> Cow<'_, str> {
    match model {
        "gemini-3-flash-a"
        | "gemini-3-flash-b"
        | "gemini-3-flash-agent"
        | "gemini-3-flash-agent-a"
        | "gemini-3-flash-agent-b" => return "gemini-3.5-flash".into(),
        "gemini-3.7-flash-safety-le" => return "gemini-3.7-flash".into(),
        "gemini-pro-orchestrator-neon" => return "gemini-4-neon".into(),
        "gemini-pro-orchestrator-g1-pro" => return "gemini-4-argon".into(),
        "gemini-pro-orchestrator" => return "gemini-4-carbon".into(),
        _ => {}
    }
    let base = [
        "-extra-low",
        "-low",
        "-medium",
        "-high",
        "-tiered",
        "-control",
        "-thinking",
        "-agent",
        "-orchestrator",
        "-trial",
        "-n",
        "-r",
    ]
    .into_iter()
    .find_map(|suffix| model.strip_suffix(suffix))
    .unwrap_or(model);
    if base == "gemini-3-flash" {
        return "gemini-3-flash-preview".into();
    }
    if base == "gemini-3.1-pro" {
        return "gemini-3.1-pro-preview".into();
    }
    if let Some(claude) = base.strip_prefix("claude-") {
        // Some conversations store the version before the family, such as Claude 4.6 Opus.
        if let Some((version, rest)) = claude.split_once('-')
            && version.starts_with(|c: char| c.is_ascii_digit())
            && let Some(family) = ["opus", "sonnet", "haiku"]
                .into_iter()
                .find(|family| rest.starts_with(family))
        {
            let suffix = &rest[family.len()..];
            return format!("claude-{family}-{version}{suffix}")
                .replace('.', "-")
                .into();
        }
        if claude.contains('.') {
            return base.replace('.', "-").into();
        }
    }
    Cow::Borrowed(base)
}

#[cfg(test)]
mod reference_tests {
    use super::*;

    #[test]
    fn reference_aliases_resolve_without_pricing_unknown_models() {
        let pricing = Pricing::bundled();
        for model in [
            "tokenharbor/glm-5.3-flash",
            "deepseek-ai/deepseek-v4-pro-0813",
            "deepseek-ai/deepseek-v4-flash-0731",
            "deepseek-ai/deepseek-v4.1-flash",
            "moonshotai/kimi-k3",
            "gpt-oss-120b-medium",
        ] {
            let record = Record::new(Agent::Pi, 1, "test", model, "id".into(), Tokens::default());
            assert!(pricing.record_rate(&record).is_some(), "{model}");
        }
        assert!(pricing.lookup("poolside/laguna-xs-2.1").is_none());
    }
}
