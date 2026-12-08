mod create_user;
mod inspire;

use laravel::schedule::{self, Schedule};

use crate::models::ApiToken;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .call(prune_expired_api_tokens)
        .name("prune-expired-api-tokens")
        .daily()
        .on_one_runner();
}

async fn prune_expired_api_tokens() -> laravel::Result<()> {
    ApiToken::prune_expired().await?;

    Ok(())
}
