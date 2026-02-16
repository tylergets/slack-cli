use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::env;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Parser, Debug)]
#[command(name = "slack-cli")]
#[command(about = "CLI for Slack user APIs")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Manage do-not-disturb status.
    Dnd {
        #[arg(value_enum)]
        status: DndStatus,

        /// Minutes to snooze when setting DND on.
        #[arg(long, default_value_t = 60)]
        minutes: u16,
    },
    /// Update your Slack status text.
    Status {
        /// Status text shown in Slack.
        text: String,

        /// Optional status emoji (example: :headphones:).
        #[arg(long, default_value = ":speech_balloon:")]
        emoji: String,

        /// Clear status after N minutes (0 means no expiration).
        #[arg(long, default_value_t = 0)]
        clear_after: u32,
    },
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, ValueEnum)]
enum DndStatus {
    On,
    Off,
}

#[derive(Debug, Deserialize)]
struct SlackDndResponse {
    ok: bool,
    error: Option<String>,
    snooze_enabled: Option<bool>,
    snooze_endtime: Option<i64>,
    snooze_remaining: Option<u16>,
}

#[derive(Debug, Deserialize)]
struct SlackBasicResponse {
    ok: bool,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
struct SlackProfileUpdate<'a> {
    status_text: &'a str,
    status_emoji: &'a str,
    status_expiration: i64,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    let cli = Cli::parse();
    let token = slack_token()?;
    let client = Client::new();

    match cli.command {
        Commands::Dnd { status, minutes } => match status {
            DndStatus::On => set_dnd_on(&client, &token, minutes).await?,
            DndStatus::Off => set_dnd_off(&client, &token).await?,
        },
        Commands::Status {
            text,
            emoji,
            clear_after,
        } => set_status_text(&client, &token, &text, &emoji, clear_after).await?,
    }

    Ok(())
}

fn slack_token() -> Result<String> {
    env::var("SLACK_TOKEN")
        .or_else(|_| env::var("SLACK_USER_TOKEN"))
        .context("Missing Slack token. Set SLACK_TOKEN in .env or your shell environment")
}

async fn set_dnd_on(client: &Client, token: &str, minutes: u16) -> Result<()> {
    if minutes == 0 {
        bail!("--minutes must be greater than 0 when turning DND on");
    }

    let response = client
        .post("https://slack.com/api/dnd.setSnooze")
        .bearer_auth(token)
        .form(&[("num_minutes", minutes.to_string())])
        .send()
        .await
        .context("Failed to call Slack dnd.setSnooze")?
        .error_for_status()
        .context("Slack returned a non-success HTTP status for dnd.setSnooze")?
        .json::<SlackDndResponse>()
        .await
        .context("Failed to parse Slack dnd.setSnooze response JSON")?;

    if !response.ok {
        bail!(
            "Slack API error from dnd.setSnooze: {}",
            response
                .error
                .unwrap_or_else(|| "unknown error".to_string())
        );
    }

    let remaining = response
        .snooze_remaining
        .map_or_else(|| "unknown".to_string(), |m| m.to_string());
    let endtime = response
        .snooze_endtime
        .map_or_else(|| "unknown".to_string(), |v| v.to_string());
    println!("DND enabled. Remaining minutes: {remaining}. End timestamp: {endtime}.");

    Ok(())
}

async fn set_dnd_off(client: &Client, token: &str) -> Result<()> {
    let response = client
        .post("https://slack.com/api/dnd.endSnooze")
        .bearer_auth(token)
        .send()
        .await
        .context("Failed to call Slack dnd.endSnooze")?
        .error_for_status()
        .context("Slack returned a non-success HTTP status for dnd.endSnooze")?
        .json::<SlackDndResponse>()
        .await
        .context("Failed to parse Slack dnd.endSnooze response JSON")?;

    if !response.ok {
        bail!(
            "Slack API error from dnd.endSnooze: {}",
            response
                .error
                .unwrap_or_else(|| "unknown error".to_string())
        );
    }

    let enabled = response
        .snooze_enabled
        .map_or_else(|| "unknown".to_string(), |v| v.to_string());
    println!("DND disabled. snooze_enabled: {enabled}.");

    Ok(())
}

async fn set_status_text(
    client: &Client,
    token: &str,
    text: &str,
    emoji: &str,
    clear_after_minutes: u32,
) -> Result<()> {
    let expiration = status_expiration(clear_after_minutes)?;
    let profile = SlackProfileUpdate {
        status_text: text,
        status_emoji: emoji,
        status_expiration: expiration,
    };

    let response = client
        .post("https://slack.com/api/users.profile.set")
        .bearer_auth(token)
        .form(&[(
            "profile",
            serde_json::to_string(&profile).context("Failed to serialize Slack profile payload")?,
        )])
        .send()
        .await
        .context("Failed to call Slack users.profile.set")?
        .error_for_status()
        .context("Slack returned a non-success HTTP status for users.profile.set")?
        .json::<SlackBasicResponse>()
        .await
        .context("Failed to parse Slack users.profile.set response JSON")?;

    if !response.ok {
        bail!(
            "Slack API error from users.profile.set: {}",
            response
                .error
                .unwrap_or_else(|| "unknown error".to_string())
        );
    }

    println!("Status updated: \"{text}\" {emoji} (expires at: {expiration}).");
    Ok(())
}

fn status_expiration(clear_after_minutes: u32) -> Result<i64> {
    if clear_after_minutes == 0 {
        return Ok(0);
    }

    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("System clock appears to be before UNIX_EPOCH")?
        .as_secs();
    let delta_secs = u64::from(clear_after_minutes) * 60;
    let expiration = now_secs
        .checked_add(delta_secs)
        .context("Status expiration overflowed")?;
    i64::try_from(expiration).context("Status expiration does not fit i64")
}
