//! Implementations shared by MCP faces of the same shape.

/// Implements the MCP face of operations without parameters that list
/// records: compact summaries unless the caller asks for `verbose` ones.
macro_rules! list_face {
    ($($operation:ty => $summary:ty),+ $(,)?) => {$(
        impl $crate::mcp::McpOperation for $operation {
            type Args = $crate::mcp::VerboseParams;
            type Shape = bool;
            type Result = $crate::mcp::Items<
                $crate::mcp::Projection<
                    $summary,
                    <<Self as $crate::Operation>::Output as IntoIterator>::Item,
                >,
            >;

            fn params(args: Self::Args) -> Result<((), bool), $crate::mcp::Invalid> {
                Ok(((), args.verbose))
            }

            fn result(output: Self::Output, verbose: bool) -> Self::Result {
                $crate::mcp::Items::project(output, verbose)
            }
        }
    )+};
}

/// Implements the MCP face of operations without parameters that return one
/// record whole, advertised by its summary's schema.
macro_rules! record_face {
    ($($operation:ty => $summary:ty),+ $(,)?) => {$(
        impl $crate::mcp::McpOperation for $operation {
            type Args = $crate::mcp::NoArgs;
            type Shape = ();
            type Result = $crate::mcp::Record<<Self as $crate::Operation>::Output, $summary>;

            fn params(_args: Self::Args) -> Result<((), ()), $crate::mcp::Invalid> {
                Ok(((), ()))
            }

            fn result(output: Self::Output, (): ()) -> Self::Result {
                $crate::mcp::Record::new(output)
            }
        }
    )+};
}

/// Implements the MCP face of operations that read one record by id.
macro_rules! get_face {
    ($($operation:ty => $summary:ty),+ $(,)?) => {$(
        impl $crate::mcp::McpOperation for $operation {
            type Args = $crate::mcp::IdParams<<Self as $crate::Operation>::Params>;
            type Shape = ();
            type Result = $crate::mcp::Record<<Self as $crate::Operation>::Output, $summary>;

            fn params(
                args: Self::Args,
            ) -> Result<(<Self as $crate::Operation>::Params, ()), $crate::mcp::Invalid> {
                Ok((args.id, ()))
            }

            fn result(output: Self::Output, (): ()) -> Self::Result {
                $crate::mcp::Record::new(output)
            }
        }
    )+};
}

/// Implements the MCP face of operations that act on one resource by id and
/// return no body: the receipt names the id.
macro_rules! by_id_face {
    ($($operation:ty),+ $(,)?) => {$(
        impl $crate::mcp::McpOperation for $operation {
            type Args = $crate::mcp::IdParams<<Self as $crate::Operation>::Params>;
            type Shape = i32;
            type Result = $crate::mcp::Receipt;

            fn params(
                args: Self::Args,
            ) -> Result<(<Self as $crate::Operation>::Params, i32), $crate::mcp::Invalid> {
                Ok((args.id, args.id.into()))
            }

            fn result((): (), id: i32) -> $crate::mcp::Receipt {
                $crate::mcp::Receipt::ids([id])
            }
        }
    )+};
}

/// Implements the MCP face of operations that send one whole resource and
/// return it as saved.
macro_rules! resource_face {
    ($($operation:ty => $summary:ty, $what:literal),+ $(,)?) => {$(
        impl $crate::mcp::McpOperation for $operation {
            type Args = $crate::mcp::ResourceParams;
            type Shape = ();
            type Result = $crate::mcp::Record<<Self as $crate::Operation>::Output, $summary>;

            fn params(
                args: Self::Args,
            ) -> Result<(<Self as $crate::Operation>::Params, ()), $crate::mcp::Invalid> {
                Ok((
                    $crate::mcp::params::decode_object(args.resource, "resource", $what)?,
                    (),
                ))
            }

            fn result(output: Self::Output, (): ()) -> Self::Result {
                $crate::mcp::Record::new(output)
            }
        }
    )+};
}

/// Arguments of a tool that acts on several resources by id.
macro_rules! ids_args {
    ($name:ident, $id:ty, $doc:literal) => {
        #[doc = concat!("Arguments of a tool that acts on several ", $doc, ".")]
        #[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            #[doc = concat!("Ids of the ", $doc, "; at least one.")]
            #[schemars(length(min = 1))]
            pub ids: Vec<$id>,
        }
    };
}
