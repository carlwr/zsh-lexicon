# @carlwr/zshref-mcp

> **Status: pre-release (alpha).** Published from the [`zsh-lexicon`](https://github.com/carlwr/zsh-lexicon) monorepo to exercise CI and packaging; the first non-alpha release has not yet been cut.

The `zshref-mcp` [Model Context Protocol](https://modelcontextprotocol.io) server as an `npx`-able package: an offline, structured reference for zsh syntax — look up a token, search the manual, print the docs for a known element — with no shell execution and no network.

An MCP client launches it as `npx -y @carlwr/zshref-mcp`; per-client setup: [README-MCP.md](https://github.com/carlwr/zsh-lexicon/blob/main/crates/zshref/README-MCP.md).

The binaries come from the dependency [`@carlwr/zshref`](https://www.npmjs.com/package/@carlwr/zshref), which also carries the `zshref` CLI; this package adds only the `zshref-mcp` command. Install one of the two globally, not both.
