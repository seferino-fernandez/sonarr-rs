# Security policy

## Supported versions

Only the latest release of each crate (`sonarr-core`, `sonarr-catalog`,
`sonarr-cli`, `sonarr-mcp`) gets security fixes. Upgrade before reporting
if you can.

## Reporting a vulnerability

Report it privately through GitHub:
[open a private security advisory](https://github.com/seferino-fernandez/sonarr-rs/security/advisories/new).
Please don't open a public issue, discussion or pull request for it.

Include:

- the affected crate and version, and the Sonarr version if it matters;
- what an attacker can do, and the steps or input that show it;
- any fix you have in mind.

The advisory thread is where the fix is discussed and the disclosure is
coordinated. Reporters are credited in the published advisory unless they ask
not to be.

## In scope

Anything that could expose your configured Sonarr API key (in logs, error
messages, process listings or MCP tool results) or write any other secret to a
log, let an MCP client run a
destructive tool that read-only mode or confirmation should have blocked, or
send requests somewhere other than the configured Sonarr server.

Output, MCP tool results and error messages show what Sonarr sent unchanged,
including any credential it returns, such as an indexer key inside a download
URL. A provider update is sent as given, so Sonarr may use a secret it kept with a
new host. Both are by design.

Vulnerabilities in Sonarr itself belong to the
[Sonarr project](https://github.com/Sonarr/Sonarr).
