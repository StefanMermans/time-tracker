use laravel::auth::{Access, policy};
use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str;
use laravel::time::{Dates, Timestamp, ToSpan};
use sha2::{Digest, Sha256};

use crate::models::User;

#[model]
pub struct ApiToken {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl ApiToken {
    pub const TOKEN_PREFIX: &str = "tt_";

    pub fn default_expiration() -> Timestamp {
        laravel::now().plus(30.days()).timestamp()
    }

    pub fn active(now: Timestamp) -> Condition {
        Self::expires_at.is_null() | Self::expires_at.gt(now)
    }

    pub fn hash(plain_text: &str) -> String {
        hex::encode(Sha256::digest(plain_text))
    }

    pub async fn issue(
        user: &User,
        name: impl Into<String>,
        expires_at: Option<Timestamp>,
    ) -> laravel::Result<(Self, String)> {
        let plain_text = format!("{}{}", Self::TOKEN_PREFIX, str::random(40));
        let token_hash = Self::hash(&plain_text);

        let token = create!(Self {
            user,
            name: name.into(),
            token_hash,
            expires_at,
        })
        .await?;

        Ok((token, plain_text))
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires_at| expires_at <= laravel::now().timestamp())
    }

    pub async fn prune_expired() -> laravel::Result<u64> {
        Self::query()
            .filter(Self::expires_at.le(laravel::now().timestamp()))
            .delete()
            .await
    }
}

pub struct ApiTokenPolicy;

#[policy]
impl ApiTokenPolicy {
    pub fn delete(user: &User, token: &ApiToken) -> Access {
        if user.id == token.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(ApiToken)]
pub struct ApiTokenFactory;

impl ApiTokenFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ApiToken> {
        create!(ApiToken {
            user: User::factory(),
            name: format!("{}'s device", fake.name()),
            token_hash: ApiToken::hash(&format!("{}{}", ApiToken::TOKEN_PREFIX, str::random(40))),
            last_used_at: None::<Timestamp>,
            expires_at: ApiToken::default_expiration(),
        })
    }

    pub fn expired(self) -> Self {
        self.state(|token, _| token.expires_at(laravel::now().minus(1.hour()).timestamp()))
    }

    pub fn never_expires(self) -> Self {
        self.state(|token, _| token.expires_at(None::<Timestamp>))
    }

    pub fn with_plain_text(self, plain_text: impl AsRef<str>) -> Self {
        let token_hash = ApiToken::hash(plain_text.as_ref());

        self.state(move |token, _| token.token_hash(token_hash.clone()))
    }
}
