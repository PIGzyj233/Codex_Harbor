# Codex Login Manager

<div align="center">
  <p><strong>A keyboard-first Rust TUI for managing multiple Codex-compatible ChatGPT OAuth profiles.</strong></p>
  <p>Stop copying <code>auth.json</code> by hand. Add accounts in the browser, switch them from the terminal, and launch <code>codex</code> on the selected profile.</p>
</div>

> Unofficial utility for people who keep separate work, personal, or test Codex accounts.

## Why It Exists

Codex normally reads a single live `CODEX_HOME/auth.json`.
If you switch between multiple accounts, manual file swapping is slow, repetitive, and easy to break.

Codex Login Manager keeps named profiles under `CODEX_HOME/external-login-manager/`, lets you switch the active profile atomically, and gives you a fast terminal workflow for login, launch, deletion, and quota checks.

## Highlights

- Multi-profile account storage inside your existing `CODEX_HOME`
- Browser-based OAuth flow with localhost callback handling
- Atomic replacement of the live `CODEX_HOME/auth.json`
- Built-in quota panel for the selected profile
- Slash-command menu with autocomplete for common actions
- Headless profile switching from the CLI
- Optional `codex` launch after switching

## Typical Flow

1. Start `clm`.
2. Press `a` or run `/add`.
3. Finish login in your browser.
4. Select a profile and press `Enter` or `u` to make it active.
5. Press `l` or run `/launch` to jump straight into Codex.
6. Use `Q` or `/quota` when you want a fresh quota snapshot.

## Quick Start

### Requirements

- Rust toolchain
- A working browser for OAuth login
- `codex` on your `PATH` if you want launch integration

### Run From Source

```bash
cargo run --release
```

### Install The Binary

```bash
cargo install --path .
clm
```

### Choose A Different Codex Home

If `CODEX_HOME` is not set, the app defaults to `~/.codex`.

```bash
clm --codex-home /path/to/.codex
```

## Headless Usage

Switch without opening the TUI:

```bash
clm --switch work
```

Switch and immediately launch Codex:

```bash
clm --switch work --launch
```

## Controls

| Action | Key | Slash command |
| --- | --- | --- |
| Move selection | `j` / `k` | - |
| Add profile | `a` | `/add` |
| Switch selected profile | `Enter` / `u` | - |
| Launch selected profile | `l` | `/launch` |
| Launch next profile | - | `/launch-next` |
| Refresh quota | `Q` | `/quota` |
| Delete selected profile | `d` | `/delete` |
| Retry last operation | - | `/retry` |
| Show help | - | `/help` |
| Cancel modal or login | `Esc` | - |
| Quit | `q` | `/quit` |

## Storage Layout

All managed profiles live under:

```text
<CODEX_HOME>/
  auth.json
  external-login-manager/
    registry.json
    profiles/
      <profile-id>/
        auth.json
        meta.json
```

- `auth.json` at the root of `CODEX_HOME` remains the live file Codex uses.
- `external-login-manager/registry.json` stores the profile index and active marker.
- Each profile keeps its own `auth.json` and `meta.json` under `profiles/<profile-id>/`.

## Safety Model

When you switch accounts, the app:

1. Reads the stored profile `auth.json`.
2. Writes a temporary file inside `CODEX_HOME`.
3. Renames it into `CODEX_HOME/auth.json`.
4. Updates `registry.json.active_profile` only after the replacement succeeds.

That keeps the live auth file swap atomic and avoids marking a profile active before the file replacement is done.

## Notes

- Do not switch accounts while another long-running Codex session is actively using `CODEX_HOME/auth.json`.
- The login flow opens a browser and waits for a localhost callback.
- Quota fetching depends on the current backend API response shape.
- `--launch` requires the `codex` executable to be installed and available on `PATH`.

## Advanced Configuration

These environment variables are useful for testing or non-default environments:

- `CODEX_HOME`
- `CODEX_LOGIN_MANAGER_QUOTA_BASE_URL`
- `CODEX_LOGIN_MANAGER_AUTH_BASE_URL`
- `CODEX_LOGIN_MANAGER_CLIENT_ID`

## Disclaimer

This is an unofficial tool and is not affiliated with OpenAI.
