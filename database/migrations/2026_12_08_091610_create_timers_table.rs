use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("timers", |table| {
            table.id();
            table.foreign_id("user_id").constrained().restrict_on_delete();
            table.timestamp("started_at");
            table.timestamp("ended_at").nullable();
            table.timestamps();

            table.index(["user_id", "started_at"]);
            table.index(["user_id", "ended_at"]);
        })
        .await
}
