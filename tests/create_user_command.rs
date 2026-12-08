use app::models::User;
use laravel::hash;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_create_user_command_creates_a_user_with_a_hashed_password(app: Application) -> laravel::Result<()> {
    app.command("create_user")
        .expects_question("Name", "Taylor")
        .expects_question("Email", "taylor@example.com")
        .expects_password("Password", "secret-password")
        .await
        .assert_successful();

    let user = User::first_where(User::email.eq("taylor@example.com"))
        .await?
        .expect("the command should create the user");

    assert_eq!(user.name, "Taylor");
    assert!(hash::check("secret-password", &user.password).await);

    Ok(())
}

#[laravel::test]
async fn the_create_user_command_fails_for_an_email_that_is_already_taken(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.command("create_user")
        .expects_question("Name", "Taylor")
        .expects_question("Email", user.email.as_str())
        .expects_password("Password", "secret-password")
        .await
        .assert_failed();

    app.assert_database_count("users", 1).await;

    Ok(())
}

#[laravel::test]
async fn the_create_user_command_normalizes_the_email_address(app: Application) -> laravel::Result<()> {
    app.command("create_user")
        .expects_question("Name", "Taylor")
        .expects_question("Email", "  Taylor@Example.COM ")
        .expects_password("Password", "secret-password")
        .await
        .assert_successful();

    let user = User::first_where(User::email.eq("taylor@example.com"))
        .await?
        .expect("the command should store the email trimmed and lowercased");

    assert_eq!(user.email, "taylor@example.com");

    Ok(())
}
