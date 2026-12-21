//! Per-kind command documentation and presentation data.

// Optional bulk arguments are the bulk flag: only bulk-capable kinds emit
// these variants. Doc literals keep clap's paragraph boundaries.
macro_rules! provider_command {
    ($command:ident, $kind:ty,
     [$($enum_doc:literal),*], [$($list_doc:literal),*],
     [$($get_doc:literal),*], $id_doc:literal,
     [$($schema_doc:literal),*], [$($create_doc:literal),*],
     [$($update_doc:literal),*],
     $(bulk $bulk_args:ty, $bulk_edit_doc:literal, $bulk_delete_doc:literal, $ids_doc:literal,)?
     [$($test_doc:literal),*], [$($test_all_doc:literal),*], [$($delete_doc:literal),*]
    ) => {
        $(#[doc = $enum_doc])*
        #[derive(Subcommand)]
        pub(crate) enum $command {
            $(#[doc = $list_doc])* List,
            $(#[doc = $get_doc])* Get {
                #[doc = $id_doc]
                id: <$kind as sonarr_core::client::providers::ProviderKind>::Id,
            },
            $(#[doc = $schema_doc])* Schema {
                /// Show the full field template for this implementation (case-insensitive).
                #[arg(long)] implementation: Option<String>,
            },
            $(#[doc = $create_doc])* Create {
                /// Path to a JSON resource, or `-` to read stdin.
                source: String,
                /// Save despite validation warnings or a failing connection test.
                #[arg(long, action = clap::ArgAction::SetTrue)] force_save: sonarr_core::models::ForceSave,
            },
            $(#[doc = $update_doc])* Update {
                /// Path to a JSON resource, or `-` to read stdin.
                source: String,
                /// Save despite validation warnings or a failing connection test.
                #[arg(long, action = clap::ArgAction::SetTrue)] force_save: sonarr_core::models::ForceSave,
            },
            $(
                #[doc = $bulk_edit_doc] BulkEdit($bulk_args),
                #[doc = $bulk_delete_doc] BulkDelete {
                    #[doc = $ids_doc]
                    #[arg(long, required = true, value_delimiter = ',')]
                    ids: Vec<<$kind as sonarr_core::client::providers::ProviderKind>::Id>,
                },
            )?
            $(#[doc = $test_doc])* Test {
                #[doc = $id_doc]
                id: <$kind as sonarr_core::client::providers::ProviderKind>::Id,
            },
            $(#[doc = $test_all_doc])* TestAll,
            $(#[doc = $delete_doc])* Delete {
                #[doc = $id_doc]
                id: <$kind as sonarr_core::client::providers::ProviderKind>::Id,
            },
        }
        impl ProviderCommand for $command {
            type Kind = $kind;
            fn input(&self) -> Input<'_, Self::Kind> {
                match self {
                    Self::Create { source, force_save } => Input::Create { source, force_save: *force_save },
                    Self::Update { source, force_save } => Input::Update { source, force_save: *force_save },
                    Self::List => Input::Other(Operation::List),
                    Self::Get { id } => Input::Other(Operation::Get(*id)),
                    Self::Schema { implementation } => Input::Other(Operation::Schema(implementation.as_deref())),
                    $(
                        Self::BulkEdit(args) => {
                            let args: &$bulk_args = args;
                            Input::Other(Operation::Bulk(BulkRequest::Edit(args)))
                        },
                        Self::BulkDelete { ids } => Input::Other(Operation::Bulk(BulkRequest::Delete(ids))),
                    )?
                    Self::Test { id } => Input::Other(Operation::Test(*id)),
                    Self::TestAll => Input::Other(Operation::TestAll),
                    Self::Delete { id } => Input::Other(Operation::Delete(*id)),
                }
            }
        }
    };
}

// Preserve absent/null versus present-but-empty fields in the flat dump.
macro_rules! provider_data {
    ($bulk:ty, $noun:literal, $receipt:literal, $fallback:literal, $empty:literal) => {
        type Bulk<'a> = $bulk;
        const SCHEMA_NOUN: &'static str = $noun;
        const RECEIPT_NOUN: &'static str = $receipt;
        const TITLE_FALLBACK: &'static str = $fallback;
        const EMPTY: &'static str = $empty;
        fn present_fields(value: &Self::Resource) -> Option<&[sonarr_core::models::Field]> {
            value.fields.as_deref()
        }
    };
}

pub(crate) use {provider_command, provider_data};
