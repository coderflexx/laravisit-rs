use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("laravisits", |table| {
            table.id();
            table.morphs("visitable");
            table.json("data");
            table.timestamps();

            table.index(["visitable_type", "visitable_id", "created_at"]);
        })
        .await
}
