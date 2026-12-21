//! Everything the adapters know about one operation besides its types.

use crate::{Adapters, Policy, View};

/// Names, safety policy, default view and queueing of one operation.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    /// Which adapters expose the operation, and as what.
    pub adapters: Adapters,
    /// Safety policy.
    pub policy: Policy,
    /// Default table and CSV view, and the MCP compact projection.
    pub view: View,
    /// The operation queues a Sonarr command and returns before the work
    /// finishes; follow it with the command's id.
    pub queued: bool,
}
