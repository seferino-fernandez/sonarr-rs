//! The database backend Sonarr is running against.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The database backend Sonarr is running against.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum DatabaseType {
        /// SQLite.
        SqLite => "sqLite",
        /// PostgreSQL.
        PostgreSql => "postgreSQL",
    }
}
