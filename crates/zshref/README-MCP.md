<!-- Not maintained during pre-release dev; re-derive at release time. -->

# zshref-mcp

> **Status: pre-release (alpha).**

The [Model Context Protocol](https://modelcontextprotocol.io) server of `zshref`: an offline, structured zsh reference as tools for any MCP-aware client. Why use it, what it covers, the guarantees it shares with the CLI: [README.md](README.md#why-zshref).

Unlike most shell-flavored MCP servers, it never executes shell or touches the host. Beyond the shared guarantees: it reads no environment variables; its only side effect is JSON-RPC frames on stdout (fatal errors on stderr).

## Setup

An MCP client launches the server over stdio — no flags, no environment variables. Two forms:

```
command: npx        args: -y @carlwr/zshref-mcp
command: zshref-mcp args: none
```

- `npx`: nothing to install beyond Node
- `zshref-mcp` on `PATH`: any channel in [README.md](README.md#install)

Per client, the `npx` form; for the binary form, replace `npx -y @carlwr/zshref-mcp` with `zshref-mcp` (no args):

```sh
# Claude Code
claude mcp add zshref -- npx -y @carlwr/zshref-mcp
```

```json
// Claude Desktop: claude_desktop_config.json (macOS: ~/Library/Application Support/Claude/;
// Windows: %APPDATA%\Claude\), under "mcpServers"; restart Claude Desktop afterwards.
// Cursor: ~/.cursor/mcp.json (global) or .cursor/mcp.json (per project), same shape.
{
  "mcpServers": {
    "zshref": { "command": "npx", "args": ["-y", "@carlwr/zshref-mcp"] }
  }
}
```

```json
// VS Code (built-in MCP client): .vscode/mcp.json in the workspace, or the
// `mcp.servers` block in user/workspace settings.
{
  "servers": {
    "zshref": { "command": "npx", "args": ["-y", "@carlwr/zshref-mcp"] }
  }
}
```

```json
// Zed: settings.json
{
  "context_servers": {
    "zshref": { "command": { "path": "npx", "args": ["-y", "@carlwr/zshref-mcp"] } }
  }
}
```

```json
// opencode: opencode.json (per project) or ~/.config/opencode/opencode.json
{
  "mcp": {
    "zshref": { "type": "local", "command": ["npx", "-y", "@carlwr/zshref-mcp"], "enabled": true }
  }
}
```

## Tools

The CLI's tool subcommands, as MCP tools: `zsh_docs` (lookup, with the markdown body), `zsh_search` (fuzzy discovery by name), `zsh_list` (enumeration), `zsh_mentions` (exact-text search, with short snippets). Descriptions and schemas come with the tools, for the agent to read.
