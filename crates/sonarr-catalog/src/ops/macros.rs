//! Builders for the faces and specs every operation declares.

/// Builds an operation's [`Adapters`](crate::Adapters).
///
/// Each face is written as `none` or as a tuple: `(group, name, about)`,
/// optionally followed by `long: "..."` and `shortcut: "..."`, for the CLI,
/// and `(name, title, description)` for MCP. A face is compiled only with its
/// adapter's feature.
macro_rules! adapters {
    (cli: $cli:tt, mcp: $mcp:tt $(,)?) => {
        $crate::Adapters {
            #[cfg(feature = "cli")]
            cli: adapters!(@cli $cli),
            #[cfg(feature = "mcp")]
            mcp: adapters!(@mcp $mcp),
        }
    };
    (@cli none) => {
        None
    };
    (@cli (
        $group:literal, $name:literal, $about:literal
        $(, long: $long:literal)? $(, shortcut: $shortcut:literal)?
    )) => {
        Some($crate::CliFace {
            group: $group,
            name: $name,
            shortcut: adapters!(@option $($shortcut)?),
            about: $crate::Text::Static($about),
            long_about: adapters!(@option $($long)?),
            display_order: None,
        })
    };
    (@mcp none) => {
        None
    };
    (@mcp ($name:literal, $title:literal, $description:literal)) => {
        Some($crate::McpFace {
            name: $name,
            title: $title,
            description: $crate::Text::Static($description),
        })
    };
    (@option) => {
        None
    };
    (@option $value:literal) => {
        Some($value)
    };
}

/// Builds an operation's [`Spec`](crate::Spec) from its faces, written as for
/// `adapters!`, its policy preset and its view.
macro_rules! spec {
    (
        cli: $cli:tt,
        mcp: $mcp:tt,
        policy: $policy:ident,
        view: $view:ident
        $(, queued: $queued:literal)? $(,)?
    ) => {
        $crate::Spec {
            adapters: adapters!(cli: $cli, mcp: $mcp),
            policy: $crate::Policy::$policy,
            view: $crate::views::$view,
            queued: spec!(@queued $($queued)?),
        }
    };
    (@queued) => {
        false
    };
    (@queued $queued:literal) => {
        $queued
    };
}
