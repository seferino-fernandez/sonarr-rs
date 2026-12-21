default:
    @just --list

# Run the complete non-mutating repository gate
verify:
    just hygiene
    cargo fmt --all --check
    just lint
    just test
    just doc
    cargo deny check
    cargo shear

# Run fast hygiene checks without modifying files
hygiene:
    typos
    tombi format --check
    tombi lint --error-on-warnings
    ast-grep scan . .github
    ast-grep test

# Run all tests and doctests, with default features and then every feature
test:
    cargo nextest run --workspace --all-targets
    cargo nextest run --workspace --all-targets --all-features
    cargo test --locked --workspace --doc
    cargo test --locked --workspace --doc --all-features

# Lint the code with Clippy: every feature, then default features
lint:
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
    cargo clippy --locked --workspace --all-targets -- -D warnings

# Build API docs, failing on rustdoc warnings: default features, then every feature
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --workspace
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --workspace --all-features

# Generate and open the project's API documentation in a browser
docs-open:
    cargo doc --no-deps --workspace --all-features --open

# Format code with rustfmt and TOML with tombi, then apply Clippy's auto-fixable suggestions
fmt:
    cargo fmt --all
    tombi format
    cargo clippy --all-targets --all-features --fix --allow-dirty --allow-staged

# Generate an HTML coverage report from nextest runs and open it in a browser
coverage:
    cargo llvm-cov nextest --workspace --all-features --open --html

# Check sonarr-core public API for SemVer compatibility against crates.io (pass extra flags such as `--baseline-rev <ref>` before the first release)
semver-check *flags:
    cargo semver-checks check-release -p sonarr-core {{ flags }}

# Print a static CLI completion script (bash|elvish|fish|nushell|powershell|zsh); redirect to install
completions shell="zsh":
    cargo run --quiet -p sonarr-cli -- completions {{shell}}

# Print a static MCP-server completion script (bash|elvish|fish|nushell|powershell|zsh); redirect to install
completions-mcp shell="zsh":
    cargo run --quiet -p sonarr-mcp -- completions {{shell}}

# Generate man pages for the CLI into <dir> (created if missing; default ./man)
man dir="man":
    cargo run --quiet -p sonarr-cli -- man {{dir}}

# Generate man pages for the MCP server into <dir> (created if missing; default ./man)
man-mcp dir="man":
    cargo run --quiet -p sonarr-mcp -- man {{dir}}

# Build the project in debug mode
build:
    cargo build

# Install both the CLI and MCP server in parallel
[parallel]
install: install-cli install-mcp

# Install the sonarr CLI tool
install-cli:
    cargo install --path crates/sonarr-cli

# Install the sonarr MCP server
install-mcp:
    cargo install --path crates/sonarr-mcp

# Launch the MCP Inspector UI against the debug build of sonarr-mcp over stdio (requires `just build` first)
inspect:
    npx -y @modelcontextprotocol/inspector@latest ./target/debug/sonarr-mcp

# Print instructions for cutting a release via release-plz
release:
    @printf '%s\n' \
        'Releases are automated by release-plz:' \
        '  1. Merge the standing release-plz PR on GitHub to bump versions and CHANGELOG.md.' \
        '  2. On push to main, release-plz publishes crates via OIDC Trusted Publishing and creates the GitHub Release.' \
        '  3. Release Binaries builds prebuilt archives and updates the Homebrew tap.'

# Build with cargo-audit (dependency metadata embedded), then scan the binaries for known vulnerabilities
audit:
    cargo auditable build --release
    cargo audit bin target/release/sonarr
    cargo audit bin target/release/sonarr-mcp

# Remove the target directory and all build artifacts
clean:
    cargo clean
