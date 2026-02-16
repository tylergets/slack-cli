# slack-cli

A small Rust CLI for toggling Slack Do Not Disturb (DND) from your terminal.

## Features

- Turn DND on for a configurable number of minutes
- Turn DND off
- Load environment variables from `.env`

## Requirements

- Rust toolchain (`cargo`)
- A Slack user token with permission to manage your own DND status

## Setup

1. Clone the repository.
2. Set your Slack token in your shell or in a `.env` file:

```bash
export SLACK_TOKEN="xoxp-..."
```

Or create `.env`:

```env
SLACK_TOKEN=xoxp-...
```

`SLACK_USER_TOKEN` is also supported as a fallback environment variable.

## Usage

Run directly with Cargo:

```bash
cargo run -- dnd on --minutes 60
cargo run -- dnd off
```

After building:

```bash
cargo build --release
./target/release/slack-cli dnd on --minutes 30
./target/release/slack-cli dnd off
```

## Command Reference

```text
slack-cli dnd <on|off> [--minutes <N>]
```

- `on`: Enables DND using Slack `dnd.setSnooze`
- `off`: Disables DND using Slack `dnd.endSnooze`
- `--minutes`: Required for practical use when `on` (default: `60`, must be > `0`)

## Development

Useful checks:

```bash
cargo fmt
cargo clippy -- -D warnings
cargo test
```

Nix users can use the provided `flake.nix` for a development shell and package build.
