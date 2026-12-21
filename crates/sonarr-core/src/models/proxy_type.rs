//! The protocol used by Sonarr's outgoing proxy.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The protocol Sonarr's proxy uses.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ProxyType {
        /// HTTP proxy.
        Http => "http",
        /// SOCKS4 proxy.
        Socks4 => "socks4",
        /// SOCKS5 proxy.
        Socks5 => "socks5",
    }
}
