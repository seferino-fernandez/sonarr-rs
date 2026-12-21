//! Yes/no switches for request parameters, so call sites name what they turn on.
//!
//! Each serializes as a JSON boolean and, behind the `clap` feature, parses
//! from `true` or `false`.

macro_rules! define_flag {
    ($(#[$meta:meta])* $name:ident, default = $default:ident) => {
        $(#[$meta])*
        ///
        /// [`Default`] is what Sonarr does when the parameter is omitted.
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
        pub enum $name {
            /// Turn the behaviour on.
            Yes,
            /// Leave the behaviour off.
            No,
        }

        impl $name {
            /// Whether the behaviour is on.
            #[must_use]
            pub const fn is_yes(self) -> bool {
                matches!(self, Self::Yes)
            }
        }

        impl ::std::default::Default for $name {
            fn default() -> Self {
                Self::$default
            }
        }

        impl ::std::convert::From<bool> for $name {
            fn from(value: bool) -> Self {
                if value { Self::Yes } else { Self::No }
            }
        }

        impl ::std::convert::From<$name> for bool {
            fn from(value: $name) -> Self {
                value.is_yes()
            }
        }

        impl ::serde::Serialize for $name {
            fn serialize<S: ::serde::Serializer>(
                &self,
                serializer: S,
            ) -> ::std::result::Result<S::Ok, S::Error> {
                serializer.serialize_bool(self.is_yes())
            }
        }

        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(
                deserializer: D,
            ) -> ::std::result::Result<Self, D::Error> {
                <bool as ::serde::Deserialize>::deserialize(deserializer).map(Self::from)
            }
        }

        #[cfg(feature = "schema")]
        impl schemars::JsonSchema for $name {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> ::std::borrow::Cow<'static, str> {
                <bool as schemars::JsonSchema>::schema_name()
            }

            fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
                <bool as schemars::JsonSchema>::json_schema(generator)
            }
        }

        #[cfg(feature = "clap")]
        impl clap::builder::ValueParserFactory for $name {
            type Parser = clap::builder::MapValueParser<clap::builder::BoolValueParser, fn(bool) -> Self>;

            fn value_parser() -> Self::Parser {
                clap::builder::TypedValueParser::map(
                    clap::builder::BoolValueParser::new(),
                    Self::from as fn(bool) -> Self,
                )
            }
        }
    };
}

define_flag!(
    /// Whether a provider is saved even when its settings fail validation or
    /// the connection test.
    ForceSave,
    default = No
);
define_flag!(
    /// Whether a provider test ignores validation warnings.
    ForceTest,
    default = No
);
define_flag!(
    /// Whether deleting a series also deletes its files from disk.
    DeleteFiles,
    default = No
);
define_flag!(
    /// Whether a deleted series is also excluded from import lists, so a list
    /// sync does not add it back.
    AddImportListExclusion,
    default = No
);
define_flag!(
    /// Whether removing a queue item also removes the download from the
    /// download client.
    RemoveFromClient,
    default = Yes
);
define_flag!(
    /// Whether a removed queue item's release is added to the blocklist.
    Blocklist,
    default = No
);
define_flag!(
    /// Whether a blocklisted release skips the automatic search for a
    /// replacement.
    SkipRedownload,
    default = No
);
