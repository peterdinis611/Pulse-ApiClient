//! MCP tools: schemas + dispatch.
mod defs;
mod dispatch;
pub(crate) mod parity;

pub(crate) use defs::tools;
pub(crate) use dispatch::dispatch_tool;
