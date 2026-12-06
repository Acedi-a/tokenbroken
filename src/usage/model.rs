use super::*;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub enum Agent {
    Codex,
    Antigravity,
    Pi,
    Omp,
    OpenCode,
    CommandCode,
    Hermes,
}

impl Agent {
    pub const ALL: [Self; 7] = [
        Self::Codex,
        Self::Antigravity,
        Self::Pi,
        Self::Omp,
        Self::OpenCode,
        Self::CommandCode,
        Self::Hermes,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Antigravity => "Antigravity",
            Self::Pi => "Pi",
            Self::Omp => "Oh My Pi",
            Self::OpenCode => "OpenCode",
            Self::CommandCode => "Command Code",
            Self::Hermes => "Hermes Agent",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Tokens {
    pub input: u64,
    pub read: u64,
    pub write: u64,
    pub output: u64,
}

impl Tokens {
    pub fn total(self) -> u64 {
        self.input + self.read + self.write + self.output
    }

    pub fn merge(&mut self, other: Self) {
        self.input += other.input;
        self.read += other.read;
        self.write += other.write;
        self.output += other.output;
    }

    pub fn delta(self, prior: Self) -> Option<Self> {
        Some(Self {
            input: self.input.checked_sub(prior.input)?,
            read: self.read.checked_sub(prior.read)?,
            write: self.write.checked_sub(prior.write)?,
            output: self.output.checked_sub(prior.output)?,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Ord, PartialOrd, Eq, PartialEq, Serialize, Deserialize)]
pub enum Speed {
    #[default]
    Standard,
    Priority,
    Ultrafast,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Record {
    pub agent: Agent,
    pub timestamp: i64,
    pub session: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<Arc<str>>,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_provider: Option<String>,
    pub id: String,
    pub tokens: Tokens,
    pub reported: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_parts: Option<[f64; 4]>,
    pub estimated: Option<f64>,
    #[serde(default)]
    pub speed: Speed,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<u64>,
}

impl Record {
    pub fn new(
        agent: Agent,
        timestamp: i64,
        session: &str,
        model: &str,
        id: String,
        tokens: Tokens,
    ) -> Self {
        Self {
            agent,
            timestamp,
            session: session.into(),
            project: None,
            model: model.into(),
            source_provider: None,
            id,
            tokens,
            reported: None,
            reported_parts: None,
            estimated: None,
            speed: Speed::Standard,
            aliases: Vec::new(),
            model_id: None,
        }
    }

    pub(super) fn provider(&self) -> Cow<'_, str> {
        let (prefix, name) = self.model.split_once('/').unwrap_or(("", &self.model));
        let known = self.source_provider.as_deref().unwrap_or(prefix).trim();
        let key = if known.bytes().any(|byte| byte.is_ascii_uppercase()) {
            Cow::Owned(known.to_ascii_lowercase())
        } else {
            Cow::Borrowed(known)
        };
        Cow::Borrowed(match key.as_ref() {
            "openai-codex" => "openai",
            "gemini" | "google-gemini" => "google",
            "zai" | "zai-org" | "z.ai" => "z-ai",
            "deepseek-ai" => "deepseek",
            "minimaxai" => "minimax",
            "" | "unknown" | "auto" => model_vendor(name).unwrap_or("unknown"),
            "antigravity-acp" => model_vendor(name).unwrap_or("antigravity-acp"),
            _ => return key,
        })
    }
}

fn model_vendor(model: &str) -> Option<&'static str> {
    [
        ("gemini-", "google"),
        ("claude-", "anthropic"),
        ("gpt-", "openai"),
        ("deepseek-", "deepseek"),
        ("qwen", "qwen"),
        ("glm-", "z-ai"),
        ("o1", "openai"),
        ("o3", "openai"),
        ("o4", "openai"),
    ]
    .into_iter()
    .find_map(|(prefix, vendor)| {
        model
            .get(..prefix.len())
            .is_some_and(|name| name.eq_ignore_ascii_case(prefix))
            .then_some(vendor)
    })
}

pub fn provider_label(key: &str) -> &str {
    match key {
        "anthropic" => "Anthropic",
        "baidu" => "Baidu",
        "deepseek" => "DeepSeek",
        "github-copilot" => "GitHub Copilot",
        "google" => "Google",
        "lmstudio" => "LM Studio",
        "meta" => "Meta",
        "minimax" => "MiniMax",
        "moonshotai" => "Moonshot AI",
        "nvidia" => "NVIDIA",
        "openai" => "OpenAI",
        "opencode" => "OpenCode",
        "openrouter" => "OpenRouter",
        "qwen" => "Qwen",
        "tokenharbor" => "TokenHarbor",
        "xiaomi" => "Xiaomi",
        "z-ai" => "Z.ai",
        "unknown" => "Sin identificar",
        _ => key,
    }
}
