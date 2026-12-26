use laravel::foundation::ApplicationBuilder;
use laravel::{Application, db};

use crate::routes;
use crate::services::engine;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_routing(|routing, _| {
            routing.web(routes::web::routes).api(routes::api::routes).health("/up");
        })
        .booted(async |_| {
            db::query!("SELECT 1").statement().await?;
            engine::run("check", Vec::new()).await?;

            Ok(())
        })
}

pub fn create() -> Application {
    configure().create()
}
