//! Process-local MCP state.
use std::sync::Mutex;
use pulse_core::MockServer;

pub(crate) static MOCK_STATE: Mutex<Option<MockServer>> = Mutex::new(None);
