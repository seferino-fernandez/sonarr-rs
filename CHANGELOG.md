# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0](https://github.com/seferino-fernandez/sonarr-rs/compare/v0.2.0...v0.3.0) - 2026-12-25

### Changed

- [**breaking**] Response fields that point at another record are `Option<LinkedId<_>>`, so a `0` from Sonarr is kept. Call `.id()` for the `Option` they had. ([#12](https://github.com/seferino-fernandez/sonarr-rs/pull/12))
- [**breaking**] The CLI and MCP server show what Sonarr said for every failure. `Error::sonarr_message` replaces `Error::validation_message`, and `Error::user_message` is new. `Authentication` and `Forbidden` hold an `ApiError`; `RateLimited` and `NotFound` have a `response` field. ([#12](https://github.com/seferino-fernandez/sonarr-rs/pull/12))
- [**breaking**] Provider updates are sent as given. A secret kept as `********` is used with the new settings, including a changed host. ([#12](https://github.com/seferino-fernandez/sonarr-rs/pull/12))

### Fixed

- Whole numbers no longer gain a decimal point. ([#12](https://github.com/seferino-fernandez/sonarr-rs/pull/12))

## [0.2.0](https://github.com/seferino-fernandez/sonarr-rs/compare/v0.1.3...v0.2.0) - 2026-12-24

### Added

- [**breaking**] show Sonarr data unmasked, with safer writes and error reports ([#10](https://github.com/seferino-fernandez/sonarr-rs/pull/10))

## [0.1.3](https://github.com/seferino-fernandez/sonarr-rs/compare/v0.1.2...v0.1.3) - 2026-12-23

### Other

- correct receipt, log level, output and exit code claims ([#8](https://github.com/seferino-fernandez/sonarr-rs/pull/8))

## [0.1.2](https://github.com/seferino-fernandez/sonarr-rs/compare/v0.1.1...v0.1.2) - 2026-12-22

### Other

- decode only the requested page in sonarr_list_series ([#6](https://github.com/seferino-fernandez/sonarr-rs/pull/6))

## [0.1.1](https://github.com/seferino-fernandez/sonarr-rs/compare/v0.1.0...v0.1.1) - 2026-12-21

### Other

- README, demo GIF, security and contributing, crate metadata ([#5](https://github.com/seferino-fernandez/sonarr-rs/pull/5))
- update dependencies, document the crates, fix two output issues ([#4](https://github.com/seferino-fernandez/sonarr-rs/pull/4))
