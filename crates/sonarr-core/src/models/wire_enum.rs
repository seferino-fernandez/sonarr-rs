//! The `wire_enum!` macro behind every upstream string enum in the models.

/// Defines an upstream string enum in one of three forms:
///
/// - `open`: for values Sonarr sends. Appends an `Other(String)` variant that
///   keeps any value the crate does not know verbatim, so a newer Sonarr
///   never fails a whole response. `FromStr` is infallible and `From<String>`
///   canonicalizes, so a known value never ends up in `Other`.
/// - `closed`: no fallback. Deserializing an unknown value fails, and
///   `FromStr` returns [`Error::InvalidInput`](crate::Error::InvalidInput).
/// - `request`: closed, for values only the client sends. Its JSON schema is
///   inlined at each use, so the closed set of values sits next to the
///   parameter it constrains.
///
/// Each variant is written `Variant => "wire"`, optionally followed by
/// `| "alias"` for extra spellings it also accepts (case-sensitively). Every
/// form generates `as_str`, `Display`, `Serialize` (all writing the wire
/// string), a string `Deserialize` and `FromStr`, and derives
/// `clap::ValueEnum` and `schemars::JsonSchema` behind the `clap` and `schema`
/// features, naming each variant's schema by its wire string and skipping
/// `Other` in both.
///
/// Doc comments and other attributes on the enum and its variants pass
/// through.
macro_rules! wire_enum {
    (
        open
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident => $wire:literal $(| $alias:literal)*,
            )+
        }
    ) => {
        #[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
        #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
        $(#[$meta])*
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                #[cfg_attr(feature = "schema", schemars(rename = $wire))]
                $variant,
            )+
            /// A value this crate does not recognize, kept verbatim so it round-trips.
            // Untagged as well as skipped, so schemars still describes the
            // known values with `anyOf`, as it does for a serde-untagged
            // fallback.
            #[cfg_attr(feature = "clap", value(skip))]
            #[cfg_attr(feature = "schema", schemars(untagged, skip))]
            Other(String),
        }

        impl $name {
            /// The wire string: a known variant's canonical value, or an
            /// [`Other`](Self::Other) value verbatim.
            #[must_use]
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $wire,)+
                    Self::Other(raw) => raw,
                }
            }
        }

        impl ::std::str::FromStr for $name {
            type Err = ::std::convert::Infallible;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Ok(Self::from_known_wire(value).unwrap_or_else(|| Self::Other(value.to_owned())))
            }
        }

        impl ::std::convert::From<String> for $name {
            fn from(value: String) -> Self {
                match Self::from_known_wire(&value) {
                    Some(known) => known,
                    None => Self::Other(value),
                }
            }
        }

        $crate::models::wire_enum::wire_enum!(@impls $name {
            $($variant => $wire $(| $alias)*,)+
        } |value| Ok(<$name as ::std::convert::From<String>>::from(value.to_owned())));
    };
    (
        closed
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident => $wire:literal $(| $alias:literal)*,
            )+
        }
    ) => {
        $crate::models::wire_enum::wire_enum!(@closed [] $(#[$meta])* $vis enum $name {
            $($(#[$variant_meta])* $variant => $wire $(| $alias)*,)+
        });
    };
    (
        request
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident => $wire:literal $(| $alias:literal)*,
            )+
        }
    ) => {
        $crate::models::wire_enum::wire_enum!(@closed [
            #[cfg_attr(feature = "schema", schemars(inline))]
        ] $(#[$meta])* $vis enum $name {
            $($(#[$variant_meta])* $variant => $wire $(| $alias)*,)+
        });
    };
    (
        @closed [$($form_meta:tt)*]
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident => $wire:literal $(| $alias:literal)*,
            )+
        }
    ) => {
        #[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
        #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
        $($form_meta)*
        $(#[$meta])*
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                #[cfg_attr(feature = "schema", schemars(rename = $wire))]
                $variant,
            )+
        }

        impl $name {
            /// The wire string of the variant.
            #[must_use]
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $wire,)+
                }
            }

            /// Every wire string and alias this enum accepts.
            const WIRE_VALUES: &'static [&'static str] = &[$($wire, $($alias,)*)+];
        }

        impl ::std::str::FromStr for $name {
            type Err = $crate::Error;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::from_known_wire(value).ok_or_else(|| {
                    $crate::Error::invalid_input(
                        stringify!($name),
                        format!(
                            "{} must be one of {}, not {value:?}",
                            stringify!($name),
                            Self::WIRE_VALUES.join(", "),
                        ),
                    )
                })
            }
        }

        $crate::models::wire_enum::wire_enum!(@impls $name {
            $($variant => $wire $(| $alias)*,)+
        } |value| $name::from_known_wire(value)
            .ok_or_else(|| ::serde::de::Error::unknown_variant(value, $name::WIRE_VALUES)));
    };
    (
        @impls $name:ident { $($variant:ident => $wire:literal $(| $alias:literal)*,)+ }
        |$value:ident| $decode:expr
    ) => {
        impl $name {
            /// The variant a known wire string or alias names.
            fn from_known_wire(value: &str) -> Option<Self> {
                match value {
                    $($wire $(| $alias)* => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl ::serde::Serialize for $name {
            fn serialize<S: ::serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct WireVisitor;

                impl ::serde::de::Visitor<'_> for WireVisitor {
                    type Value = $name;

                    fn expecting(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                        f.write_str(concat!("a ", stringify!($name), " string"))
                    }

                    fn visit_str<E: ::serde::de::Error>(self, $value: &str) -> Result<$name, E> {
                        $decode
                    }
                }

                deserializer.deserialize_str(WireVisitor)
            }
        }
    };
}

pub(crate) use wire_enum;
