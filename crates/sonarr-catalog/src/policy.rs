//! Safety policies: the one source of MCP annotations and of which operations
//! are destructive.

/// An operation's safety policy.
///
/// Every preset sets `destructive` explicitly (`Some(false)` for reads and
/// non-destructive writes, `Some(true)` for destructive operations). An
/// operation is destructive when `destructive` is `Some(true)`; the CLI asks
/// before running it and the MCP server asks for confirmation, for the calls
/// [`Operation::needs_confirmation`](crate::Operation::needs_confirmation)
/// names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    /// The operation only reads.
    pub read_only: bool,
    /// The operation may destroy data or interrupt service.
    pub destructive: Option<bool>,
    /// Repeating the operation with the same input has no further effect.
    pub idempotent: bool,
    /// The operation may contact services outside Sonarr.
    pub open_world: bool,
}

impl Policy {
    /// Reads Sonarr's own state.
    pub const READ: Self = Self {
        read_only: true,
        destructive: Some(false),
        idempotent: true,
        open_world: false,
    };
    /// Reads through indexers or metadata sources, such as a series lookup or
    /// a release search.
    pub const SEARCH: Self = Self {
        open_world: true,
        ..Self::READ
    };
    /// Creates a resource, or starts work, that may contact an outside service.
    pub const EXTERNAL_CREATE: Self = Self {
        read_only: false,
        destructive: Some(false),
        idempotent: false,
        open_world: true,
    };
    /// Replaces a resource whose validation may contact an outside service.
    pub const EXTERNAL_UPDATE: Self = Self {
        idempotent: true,
        ..Self::EXTERNAL_CREATE
    };
    /// Creates a resource, or starts work, without contacting an outside service.
    pub const CLOSED_CREATE: Self = Self {
        open_world: false,
        ..Self::EXTERNAL_CREATE
    };
    /// Replaces a resource without contacting an outside service.
    pub const CLOSED_UPDATE: Self = Self {
        open_world: false,
        ..Self::EXTERNAL_UPDATE
    };
    /// Replaces state in a way that loses data, such as a bulk edit that moves
    /// files or a backup restore.
    pub const DESTRUCTIVE_UPDATE: Self = Self {
        destructive: Some(true),
        ..Self::CLOSED_UPDATE
    };
    /// Permanently deletes resources.
    pub const DELETE: Self = Self {
        read_only: false,
        destructive: Some(true),
        idempotent: true,
        open_world: false,
    };
    /// Tests, grabs and queued commands that contact outside services.
    pub const EXTERNAL_ACTION: Self = Self::EXTERNAL_CREATE;
    /// Outside work that may also destroy data, such as an arbitrary command.
    pub const DESTRUCTIVE_EXTERNAL_ACTION: Self = Self {
        destructive: Some(true),
        ..Self::EXTERNAL_ACTION
    };
    /// Restarts or stops the Sonarr process.
    pub const PROCESS_ACTION: Self = Self {
        read_only: false,
        destructive: Some(true),
        idempotent: false,
        open_world: false,
    };

    /// Whether the operation may destroy data or interrupt service.
    #[must_use]
    pub const fn is_destructive(&self) -> bool {
        matches!(self.destructive, Some(true))
    }
}
