# A locked folder for Claude Code

Use it when Claude should reach Sioul and nothing else on the computer. Start Claude Code with the launcher, from anywhere:

    contrib/claude-locked/claude-locked.sh

It runs `claude --mcp-config .mcp.json --tools "" --strict-mcp-config` in this folder, then what you give it (a prompt, a flag): no built-in tool at all (no terminal, no file, no web, no subagent, no message to another session), and only the MCP server named in `.mcp.json`, Sioul's (`sioul mcp`; with `sioul` not on the `PATH`, put its full path in `command`). Other servers (yours for every project, other projects', plugins') are not started.

`.claude/settings.json` is a second layer, for a plain `claude` started in this folder: the same tools denied by name (Claude Code then removes them from the session, and a deny wins over any allow of another settings file), every plugin's and claude.ai connector's tools denied (`mcp__plugin_*`, `mcp__claude_ai_*`), only the `sioul` server allowed (`allowedMcpServers`), claude.ai connectors and the Artifact tool turned off, bypassing permissions turned off. Sioul's tools need no confirmation.

What it cannot lock, said plainly:

- A name list goes stale: a tool Claude Code adds later is not in the settings' deny list. The launcher's `--tools ""` covers it; a plain `claude` does not.
- `allowedMcpServers` matches a server by the name it was given, which anyone can give to any server; and an allowlist in your own user settings is merged with this one and widens it. Claude Code's documentation says a server name is not a security control.
- Your own hooks (in `~/.claude/settings.json` or a plugin) still run their commands on their events: they are your configuration, not something Claude decides.
- Connectors that a cloud host delivers to a session stay on; the settings apply only to a session started in this folder.
- Started inside a git repository (this folder in Sioul's checkout), « Yes, don't ask again » answers are written to that repository's `.claude/settings.local.json`; its allow rules are read too, and a deny here still wins.

A stricter start, at a cost: `claude-locked.sh --restricted` makes Claude Code ignore every settings file (yours, the project's, this folder's), so your own hooks and a user-level server allowlist no longer apply, and bypassing permissions is refused. It also drops this folder's allow rule: every call to one of Sioul's tools then asks you first.

Copy the folder anywhere you like; it holds no data. What Sioul gives an agent is still decided in Settings ▸ AI agents. A deny rule applies at once; the allow rule and the server wait until Claude Code asks you to trust the folder, once.

Claude on a phone reaches this session by Remote Control (the Claude app drives Claude Code on the computer): nothing is opened on the phone, and no Sioul server listens on a network. More: docs/mcp.md, "A locked folder for Claude Code". Settings and flags checked against Claude Code's documentation on 23 December 2026.
