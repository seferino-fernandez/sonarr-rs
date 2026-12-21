//! Where a quality's source media comes from.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Where a release's source media comes from.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum QualitySource {
        /// The source is not known.
        Unknown => "unknown",
        /// Broadcast television.
        Television => "television",
        /// Unprocessed broadcast television capture.
        TelevisionRaw => "televisionRaw",
        /// A web download.
        Web => "web",
        /// A web rip.
        WebRip => "webRip",
        /// DVD.
        Dvd => "dvd",
        /// Blu-ray.
        Bluray => "bluray",
        /// Unprocessed Blu-ray capture.
        BlurayRaw => "blurayRaw",
    }
}
