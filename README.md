# Codex Login Manager

A standalone Rust TUI for managing Codex-compatible ChatGPT OAuth profiles outside the main Codex login flow.

## What It Does

- stores multiple Codex-compatible ChatGPT OAuth profiles under your `CODEX_HOME`
- lets you switch the active Codex account from a TUI
- keeps stored profile `auth.json` files compatible with Codex
- fetches quota details for the selected profile

## Hotkeys

- `j` / `k` - move selection
- `a` - start add-account login flow
- `Enter` / `u` - switch to the selected account
- `l` - switch to the selected account and launch `codex`
- `Q` - refresh quota for the selected account
- `d` - open remove confirmation for the selected account
- `Esc` - cancel the active modal
- `q` - quit

## Storage Layout

Profiles are stored under:

```text
<CODEX_HOME>/external-login-manager/
  registry.json
  profiles/
    <profile-id>/
      auth.json
      meta.json
```

- `registry.json` stores the profile index and the manager's active profile marker
- `profiles/<profile-id>/auth.json` stores the Codex-compatible auth payload
- `profiles/<profile-id>/meta.json` stores display metadata such as email, plan, and timestamps

## Login Flow

- the add-account flow starts from inside the TUI
- the app opens a browser-oriented OAuth flow and waits for the localhost callback
- on success, the new profile is stored under `profiles/<profile-id>/`
- on cancel or failure, the TUI returns to the main account list

## Switching Behavior

When you switch accounts, the app:

1. reads the selected stored profile `auth.json`
2. writes a temp file in `CODEX_HOME`
3. renames it into `CODEX_HOME/auth.json`
4. updates `registry.json.active_profile` only after the replacement succeeds

That means the live Codex auth file is replaced atomically, and the active marker only changes after a successful switch.

## Warning

Do not switch accounts while another long-running Codex session is actively using `CODEX_HOME/auth.json`. Wait for the other session to finish first.

## CLI Flags

- `--switch <profile-id>` — switch to a profile by ID without opening the TUI
- `--launch` — after switching, launch `codex` (requires `--switch`)
- `--codex-home <path>` — override the default `CODEX_HOME` path

Examples:

```sh
# switch to a profile headlessly
clm --switch work

# switch and launch codex in one step
clm --switch work --launch
```
