#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Starts Claude Code with Sioul's tools alone: no built-in tool at all
# (--tools ""), and only the MCP server named in this folder's .mcp.json
# (--strict-mcp-config skips the servers of ~/.claude.json, of other
# projects and of plugins). The folder's .claude/settings.json is the second
# layer: the same tools denied by name, bypassing turned off. Flags checked
# against Claude Code's CLI reference on 23 December 2026.
cd "$(dirname "$0")" || { echo "claude-locked: cannot enter the folder of this script" >&2; exit 1; }
command -v claude >/dev/null 2>&1 || { echo "claude-locked: Claude Code (the claude command) is not on the PATH: install it first" >&2; exit 1; }
# --mcp-config takes several files: a flag that takes none (--strict-mcp-config) ends that list
# before "$@", so that a prompt given to the launcher is never read as a second file (review 18 R18-6).
exec claude --mcp-config .mcp.json --tools "" --strict-mcp-config "$@"
