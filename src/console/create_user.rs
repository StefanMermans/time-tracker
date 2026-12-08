use laravel::{
    console::{Console, command},
    model::create,
};

use crate::models::User;

#[command("create_user")]
async fn create_user(console: &mut Console) -> laravel::Result<()> {
    let name = console.ask("Name").await?;
    let email = console.ask("Email").await?;
    let password = console.password("Password").await?;

    create!(User {
        name: name,
        email: email,
        password: password,
    })
    .await?;

    Ok(())
}
