//! Claude integration for fushion.
//!
//! - [`session`]: shared build state on disk.
//! - [`blender`]: designs written as Blender scripts against the bundled design kit.
//! - [`claude_api`]: the Messages API tool loop (bring your own API key).
//! - [`claude_code`]: drive the user's Claude Code CLI (their subscription)
//!   with fushion's MCP server attached.
//! - [`codex`]: the same through the user's Codex CLI (GPT Sol by default).

pub mod blender;
mod brick_colours;
pub mod claude_api;
pub mod claude_code;
pub mod codex;
pub mod custom;
pub mod details;
pub mod filaments;
pub mod jobs;
pub mod picture_colours;
pub mod session;

pub use session::{BuildOutput, ExportJob, Session};
