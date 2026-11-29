//! Local AI model for tidying dictated text.
//!
//! The engine (llama.cpp) is compiled into Spenmanship and the model file ships
//! with the app or is downloaded from inside it. Nothing runs as a separate
//! program or service, and no text leaves the PC.
//!
//! Every engine implements [`LlmEngine`] so other local models can be added later.

pub mod cleanup;
pub mod command;
pub mod llama;

use anyhow::Result;
use std::time::Duration;

pub struct Generation {
    /// Hard limit on new tokens.
    pub max_tokens: usize,
    /// Give up (and let the caller fall back to the rule-based tidy-up) after this long.
    pub deadline: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    System,
    User,
    Assistant,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::System => "system",
            Role::User => "user",
            Role::Assistant => "assistant",
        }
    }
}

pub trait LlmEngine: Send + Sync {
    /// Continue a chat and return the assistant's reply. Greedy (deterministic)
    /// decoding: the same input always gives the same output.
    fn chat(&self, messages: &[(Role, String)], gen: &Generation) -> Result<String>;
}
