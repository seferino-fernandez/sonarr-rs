#![doc = include_str!("../README.md")]

mod adapters;
pub mod items;
#[cfg(feature = "mcp")]
pub mod mcp;
mod operation;
pub mod ops;
mod policy;
mod spec;
mod text;
pub mod view;
pub mod views;
mod visit;

pub use adapters::Adapters;
#[cfg(feature = "cli")]
pub use adapters::CliFace;
#[cfg(feature = "mcp")]
pub use adapters::McpFace;
pub use operation::{Failure, Operation};
pub use policy::Policy;
pub use spec::Spec;
pub use text::Text;
pub use view::{Column, View};
pub use visit::{Visitor, visit};
