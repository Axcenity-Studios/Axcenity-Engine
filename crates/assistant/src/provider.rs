//! Who the assistant talks to: a [`Preset`] for each kind of provider, and
//! the [`Connection`]s the user made from them (an address, a model and
//! how many tools to send), saved with the editor's settings. Keys aren't
//! part of a connection: they live in the credential store ([`key_host`])
//! or in the provider's environment variable ([`Preset::key_variable`]).

use axcenity_mcp::Profile;
use serde::{Deserialize, Serialize};

/// The two request shapes every provider speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    /// Anthropic's Messages API (`/messages`), for Claude.
    Anthropic,
    /// The Chat Completions shape (`/chat/completions`) that OpenAI made
    /// and nearly every other provider and local server copies: Gemini's
    /// compatible endpoint, OpenRouter, Groq, Mistral, DeepSeek, xAI,
    /// Ollama, LM Studio, llama.cpp, vLLM and Jan.
    OpenAi,
}

/// A kind of provider, with its usual address and where to get a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Preset {
    Anthropic,
    OpenAi,
    Gemini,
    OpenRouter,
    Groq,
    Mistral,
    DeepSeek,
    Xai,
    Together,
    Ollama,
    LmStudio,
    /// Any other server with a Chat Completions endpoint (llama.cpp,
    /// vLLM, Jan, a company proxy).
    Custom,
}

impl Preset {
    /// In the order the Settings page lists them: the big hosted ones,
    /// the routers and fast hosts, then the ones on this computer.
    pub const ALL: [Preset; 12] = [
        Preset::Anthropic,
        Preset::OpenAi,
        Preset::Gemini,
        Preset::OpenRouter,
        Preset::Groq,
        Preset::Mistral,
        Preset::DeepSeek,
        Preset::Xai,
        Preset::Together,
        Preset::Ollama,
        Preset::LmStudio,
        Preset::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Anthropic => "Anthropic (Claude)",
            Preset::OpenAi => "OpenAI (GPT)",
            Preset::Gemini => "Google (Gemini)",
            Preset::OpenRouter => "OpenRouter",
            Preset::Groq => "Groq",
            Preset::Mistral => "Mistral",
            Preset::DeepSeek => "DeepSeek",
            Preset::Xai => "xAI (Grok)",
            Preset::Together => "Together AI",
            Preset::Ollama => "Ollama (on this computer)",
            Preset::LmStudio => "LM Studio (on this computer)",
            Preset::Custom => "Other OpenAI-compatible server",
        }
    }

    pub fn format(self) -> Format {
        match self {
            Preset::Anthropic => Format::Anthropic,
            _ => Format::OpenAi,
        }
    }

    /// The address a new connection starts with: the API's base, which
    /// `/messages`, `/chat/completions` and `/models` go after.
    pub fn address(self) -> &'static str {
        match self {
            Preset::Anthropic => "https://api.anthropic.com/v1",
            Preset::OpenAi => "https://api.openai.com/v1",
            Preset::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            Preset::OpenRouter => "https://openrouter.ai/api/v1",
            Preset::Groq => "https://api.groq.com/openai/v1",
            Preset::Mistral => "https://api.mistral.ai/v1",
            Preset::DeepSeek => "https://api.deepseek.com/v1",
            Preset::Xai => "https://api.x.ai/v1",
            Preset::Together => "https://api.together.xyz/v1",
            Preset::Ollama => "http://localhost:11434/v1",
            Preset::LmStudio => "http://localhost:1234/v1",
            Preset::Custom => "http://localhost:8080/v1",
        }
    }

    /// Whether it runs on the user's own computer, where there's usually
    /// no key, a small context and a small model.
    pub fn local(self) -> bool {
        matches!(self, Preset::Ollama | Preset::LmStudio | Preset::Custom)
    }

    /// Whether it needs a key to answer at all.
    pub fn needs_key(self) -> bool {
        !self.local()
    }

    /// The environment variable the provider's own tools read the key
    /// from; used when no key is saved for the connection.
    pub fn key_variable(self) -> Option<&'static str> {
        Some(match self {
            Preset::Anthropic => "ANTHROPIC_API_KEY",
            Preset::OpenAi => "OPENAI_API_KEY",
            Preset::Gemini => "GEMINI_API_KEY",
            Preset::OpenRouter => "OPENROUTER_API_KEY",
            Preset::Groq => "GROQ_API_KEY",
            Preset::Mistral => "MISTRAL_API_KEY",
            Preset::DeepSeek => "DEEPSEEK_API_KEY",
            Preset::Xai => "XAI_API_KEY",
            Preset::Together => "TOGETHER_API_KEY",
            Preset::Ollama | Preset::LmStudio | Preset::Custom => return None,
        })
    }

    /// Where the user gets a key (or the program), shown as a link.
    pub fn key_page(self) -> &'static str {
        match self {
            Preset::Anthropic => "https://platform.claude.com/settings/keys",
            Preset::OpenAi => "https://platform.openai.com/api-keys",
            Preset::Gemini => "https://aistudio.google.com/apikey",
            Preset::OpenRouter => "https://openrouter.ai/settings/keys",
            Preset::Groq => "https://console.groq.com/keys",
            Preset::Mistral => "https://console.mistral.ai/api-keys",
            Preset::DeepSeek => "https://platform.deepseek.com/api_keys",
            Preset::Xai => "https://console.x.ai",
            Preset::Together => "https://api.together.ai/settings/api-keys",
            Preset::Ollama => "https://ollama.com/download",
            Preset::LmStudio => "https://lmstudio.ai",
            Preset::Custom => "",
        }
    }

    /// A model to start with, where one is a safe guess; the others are
    /// picked from the provider's own list ("Get models").
    pub fn first_model(self) -> &'static str {
        match self {
            Preset::Anthropic => "claude-opus-5-6",
            _ => "",
        }
    }

    /// Models offered before the provider's list has been fetched.
    pub fn known_models(self) -> &'static [&'static str] {
        match self {
            Preset::Anthropic => &["claude-opus-5-6", "claude-sonnet-5-6", "claude-haiku-5-5"],
            _ => &[],
        }
    }

    /// How much of the conversation a model of this kind is assumed to
    /// hold, in tokens, until the user says otherwise. Local servers often
    /// run with small contexts (Ollama's default is 4k; the guide asks for
    /// 32k).
    pub fn context(self) -> u32 {
        if self.local() { 32_768 } else { 128_000 }
    }
}

/// How many of the MCP tools a connection sends with every message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolSet {
    /// Lite for models on this computer, Standard for hosted ones.
    #[default]
    Auto,
    Lite,
    Standard,
    Full,
}

impl ToolSet {
    pub const ALL: [ToolSet; 4] = [
        ToolSet::Auto,
        ToolSet::Lite,
        ToolSet::Standard,
        ToolSet::Full,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ToolSet::Auto => "Automatic",
            ToolSet::Lite => "Basic",
            ToolSet::Standard => "Standard",
            ToolSet::Full => "Everything",
        }
    }
}

/// One model the user can chat with: a provider's address, the model and
/// how much to send it. Saved with the editor's settings (never the key).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    /// Stays the same for the connection's life: its key is kept under it.
    pub id: String,
    /// What the model picker shows; empty shows the model.
    #[serde(default)]
    pub name: String,
    pub preset: Preset,
    pub address: String,
    pub model: String,
    /// The provider's models as last fetched, for the picker.
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub tools: ToolSet,
    /// Whether the model reads pictures: then it gets `view_capture`.
    #[serde(default)]
    pub pictures: bool,
    /// How many tokens of conversation the model holds (see
    /// [`Preset::context`]); 0 for the preset's.
    #[serde(default)]
    pub context: u32,
}

impl Connection {
    /// A new connection to `preset` at its usual address. `id` must not be
    /// any other connection's.
    pub fn new(preset: Preset, id: impl Into<String>) -> Connection {
        Connection {
            id: id.into(),
            name: String::new(),
            preset,
            address: preset.address().to_owned(),
            model: preset.first_model().to_owned(),
            models: Vec::new(),
            tools: ToolSet::Auto,
            pictures: !preset.local(),
            context: 0,
        }
    }

    pub fn format(&self) -> Format {
        self.preset.format()
    }

    /// The name the model picker shows.
    pub fn title(&self) -> String {
        let model = if self.model.is_empty() {
            "no model chosen"
        } else {
            &self.model
        };
        if self.name.trim().is_empty() {
            format!("{model} · {}", short_label(self.preset))
        } else {
            self.name.trim().to_owned()
        }
    }

    /// The tools' profile: [`ToolSet::Auto`] picks lite for local models.
    pub fn profile(&self) -> Profile {
        match self.tools {
            ToolSet::Auto if self.preset.local() => Profile::Lite,
            ToolSet::Auto | ToolSet::Standard => Profile::Standard,
            ToolSet::Lite => Profile::Lite,
            ToolSet::Full => Profile::Full,
        }
    }

    pub fn context(&self) -> u32 {
        if self.context == 0 {
            self.preset.context()
        } else {
            self.context
        }
    }

    /// The address without a trailing `/`, so paths can follow it.
    pub fn base(&self) -> &str {
        self.address.trim().trim_end_matches('/')
    }
}

/// The preset's name without its note, for the picker.
fn short_label(preset: Preset) -> &'static str {
    match preset {
        Preset::Anthropic => "Anthropic",
        Preset::OpenAi => "OpenAI",
        Preset::Gemini => "Google",
        Preset::Ollama => "Ollama",
        Preset::LmStudio => "LM Studio",
        Preset::Custom => "custom server",
        other => other.label(),
    }
}

/// The name a connection's key is kept under in the credential store: one
/// per connection, so two accounts at one provider don't share a key.
pub fn key_host(id: &str) -> String {
    let id: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    format!("assistant-{id}.axcenity")
}

/// Reads a saved list of connections; anything unreadable gives none.
pub fn connections_from_text(text: &str) -> Vec<Connection> {
    serde_json::from_str(text).unwrap_or_default()
}

pub fn connections_to_text(connections: &[Connection]) -> String {
    serde_json::to_string(connections).unwrap_or_else(|_| "[]".to_owned())
}
