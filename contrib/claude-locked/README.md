# A locked folder for Claude Code

Start Claude Code from this folder (`cd contrib/claude-locked`, then `claude`) when Claude should reach Sioul and nothing else on the computer: no terminal, no file read or written, no web. Its `.claude/settings.json` denies those tools by name, so Claude Code removes them from the session; Sioul's tools (`mcp__sioul__*`) need no confirmation; bypassing permissions is turned off. Its `.mcp.json` names Sioul's server (`sioul mcp`); with `sioul` not on the `PATH`, put its full path in `command`.

Copy the folder anywhere you like; it holds no data. What Sioul gives an agent is still decided in Settings ▸ AI agents. A deny rule in this folder applies at once, before the folder is trusted; the allow rule and the server wait until Claude Code asks you to trust the folder, once.

Claude on a phone reaches this session by Remote Control (the Claude app drives Claude Code on the computer): nothing is opened on the phone, and no Sioul server listens on a network. More: docs/mcp.md, "A locked folder for Claude Code".
