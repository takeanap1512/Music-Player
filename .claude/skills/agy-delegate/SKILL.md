---
name: agy-delegate
description: Delegate lightweight, well-scoped coding tasks to the official Antigravity CLI (agy) subagent, then review its changes. Use for boilerplate, small UI components, unit tests, local refactoring, lint/type fixes, documentation, or standalone helper scripts after planning. Trigger when the user asks to delegate routine coding to Antigravity/agy or when a task can be cleanly handed off while Claude plans and reviews.
---

# Antigravity CLI (`agy`) Subagent Delegation

Use this skill to follow a **Plan → Delegate → Review** workflow: Claude handles architecture, planning, and final code review; the official Antigravity CLI (`agy`) executes well-scoped implementation tasks.

## 1. When to Delegate vs. Do Directly

**Delegate to `agy` when the task is:**
- Boilerplate code, CRUD endpoints, DTOs, schemas, or repetitive mappings.
- Isolated UI components, styling tweaks, or responsive layout updates.
- Unit tests, mock data, fixtures, or documentation (README, JSDoc, comments).
- Local refactoring across 1–3 files, lint/type fixes, or small standalone scripts.

**Do NOT delegate (handle directly in Claude Code) when:**
- Designing system architecture, planning multi-step features, or resolving ambiguous requirements.
- Debugging complex cross-module bugs or subtle race conditions.
- Modifying security-critical logic (authentication, authorization, payments, destructive migrations).
- Making trivial 1–3 line edits where invoking a subagent adds unnecessary overhead.
- The project has no stack or conventions yet for the task to follow. Set those up first.

## 2. Compliance, Safety & Rate-Limit Rules

- **Official CLI only:** Invoke the unmodified `agy` binary directly. Never use OAuth shims, third-party bridges, or model proxies.
- **No secrets:** The prompt and any files `agy` reads are sent to Google. Never include `.env` contents, API keys, tokens, or personal data, and never point `agy` at files that hold them.
- **No blanket approval:** Never pass `--dangerously-skip-permissions`.
- **Single self-contained handoff:** Pass one complete, clearly scoped task per `agy -p` call. Do not wrap `agy` in tight automated loops or fire rapid-fire requests that could trigger rate limits.
- **Fallback cleanly:** If `agy` fails, hits a rate limit, or produces incomplete output after 1 retry, stop delegating and complete the edit directly in Claude Code.

## 3. Execution Workflow

### Step 1: Plan & Scope
Before calling `agy`, identify:
- Exact target file paths to create or modify.
- Existing conventions (framework, types, styling, naming) to follow.
- Explicit boundaries (what NOT to touch).

Then run `git status`. Start from a clean tree so `agy`'s changes can be told apart from the user's. If there are uncommitted changes, ask the user how to proceed; do not stash, discard, or commit them on your own.

### Step 2: Run `agy -p`
Run `agy` via the Bash tool with the tool timeout set to `600000` ms, or run it in the background. If it fails because the Bash sandbox blocks it (for example, it cannot open a local port or write to `~/.gemini/`), retry outside the sandbox.

Use a heredoc to avoid shell-escaping bugs with quotes or code snippets:

```bash
PROMPT=$(cat <<'EOF'
Task: <concise description of the change>

Target files:
- <path/to/file1>
- <path/to/file2>

Requirements:
1. <specific requirement>
2. <specific requirement>

Constraints:
- Follow existing code style and types in the referenced files.
- Do not modify unrelated files or install new dependencies.
- Summarize the exact files changed when finished.
EOF
)

agy -p "$PROMPT" --mode accept-edits --print-timeout 9m --output-format json
```

### Step 3: Review
A zero exit code does not prove the task is complete.

1. Check the JSON result. Treat the run as incomplete if `finished_reason` is present or `denied_actions` is non-empty.
2. Run `git status` and `git diff`, and read any new untracked files.
3. Confirm that only the listed target files changed. Tell the user about any other change before reverting it.
4. Read the changes for correctness and consistency with project conventions.
5. Run the project's lint, type check, and tests, if they exist.
6. Fix small issues directly. Retry `agy` at most once.
7. Report to the user what `agy` changed, what you fixed, and what was not verified.
