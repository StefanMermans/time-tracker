use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, ToSpan};

use crate::models::User;

#[model]
pub struct Timer {
    pub id: u64,
    pub user_id: u64,
    pub started_at: Timestamp,
    pub ended_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

pub struct TimerPolicy;

#[policy]
impl TimerPolicy {
    pub fn view(user: &User, timer: &Timer) -> Access {
        Self::owner_only(user, timer)
    }

    pub fn update(user: &User, timer: &Timer) -> Access {
        Self::owner_only(user, timer)
    }

    pub fn delete(user: &User, timer: &Timer) -> Access {
        Self::owner_only(user, timer)
    }
}

impl TimerPolicy {
    fn owner_only(user: &User, timer: &Timer) -> Access {
        if user.id == timer.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(Timer)]
pub struct TimerFactory;

impl TimerFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Timer> {
        create!(Timer {
            user: User::factory(),
            started_at: fake.past(30.days()),
            ended_at: None,
        })
    }

    pub fn ended(self) -> Self {
        self.state(|timer, fake| {
            let start = fake.past(30.days());
            let end = fake.between(start, laravel::now());

            timer.started_at(start).ended_at(end)
        })
    }
}
