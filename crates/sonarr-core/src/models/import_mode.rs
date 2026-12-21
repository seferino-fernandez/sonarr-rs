//! How a manual import moves files into the library.

use super::wire_enum::wire_enum;

wire_enum! {
    request
    /// How Sonarr's manual import command transfers each file. There is no
    /// default: the caller always chooses.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ImportMode {
        /// Let Sonarr decide: copy (or hardlink) files the download client still
        /// needs, such as a torrent that is still seeding, and move the rest.
        Auto => "auto",
        /// Move the files, removing them from the source folder.
        Move => "move",
        /// Copy (or hardlink) the files, leaving the source in place.
        Copy => "copy",
    }
}

#[cfg(test)]
mod tests {
    use super::ImportMode;

    #[test]
    fn keeps_known_values_and_rejects_unknown_ones() {
        serde_json::from_value::<ImportMode>(serde_json::json!("someFutureValue")).unwrap_err();
        for (wire, mode) in [
            ("auto", ImportMode::Auto),
            ("move", ImportMode::Move),
            ("copy", ImportMode::Copy),
        ] {
            let json = serde_json::Value::String(wire.to_string());
            let parsed: ImportMode = serde_json::from_value(json.clone()).unwrap();
            assert_eq!(parsed, mode);
            assert_eq!(serde_json::to_value(&parsed).unwrap(), json);
            assert_eq!(parsed.to_string(), wire);
        }
    }
}
