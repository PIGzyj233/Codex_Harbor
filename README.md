# Codex Login Manager

<div align="center">
  <p><strong>A keyboard-first Rust TUI for managing multiple Codex-compatible ChatGPT OAuth profiles.</strong></p>
  <p>Stop copying <code>auth.json</code> by hand. Add accounts in the browser, switch them from the terminal, and launch <code>codex</code> on the selected profile.</p>
  <p>
    <img src="docs/img/quoat.png" alt="Codex Login Manager TUI showing account selection, profile details, and quota panels" width="960" />
  </p>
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
2. Type `/` to open the command menu, then run `/add`.
3. Finish login in your browser.
4. Use `↑` / `↓` to select a profile and press `Enter` to make it active.
5. Type `/launch` to jump straight into Codex.
6. Type `/quota` when you want a fresh quota snapshot.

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

The current TUI is command-driven: use the bottom input bar plus a slash-command menu instead of single-letter hotkeys.

| Context | Control | What it does |
| --- | --- | --- |
| Main list | `↑` / `↓` | Move the account selection |
| Main list | `Enter` | Switch to the selected profile |
| Anywhere | `/` | Open the slash-command menu |
| Command menu | `↑` / `↓` | Move through matching commands |
| Command menu | `Enter` | Run the highlighted command |
| Command input | `Tab` | Autocomplete when there is a unique slash-command match |
| Command input | `Backspace` | Edit the current command filter |
| Command input | `←` / `→` | Move the text cursor inside the input |
| Modal or command menu | `Esc` | Close the modal, clear input, or cancel login |

Available slash commands:

- `/add`
- `/delete`
- `/launch`
- `/launch-next`
- `/quota`
- `/retry`
- `/help`
- `/quit`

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
