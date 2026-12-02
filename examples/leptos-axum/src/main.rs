#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() {
    use std::sync::Arc;

    use axum::{Router, middleware::from_fn, routing::get};
    use leptos::{config::get_configuration, context::provide_context};
    use leptos_axum::{LeptosRoutes, generate_route_list};
    use shield::{Shield, ShieldOptions};
    use shield_bootstrap::BootstrapLeptosStyle;
    use shield_email::{EmailMethod, EmailOptions, TracingSender};
    use shield_examples_leptos_axum::app::*;
    use shield_leptos_axum::{AuthRoutes, ShieldLayer, auth_required, provide_axum_integration};
    use shield_memory::{MemoryStorage, User};
    use shield_oidc::{Keycloak, OidcMethod};
    use time::Duration;
    use tokio::net::TcpListener;
    use tower_sessions::{Expiry, MemoryStore, SessionManagerLayer};
    use tracing::{info, level_filters::LevelFilter};

    // Initialize tracing
    tracing_subscriber::fmt()
        .with_max_level(LevelFilter::DEBUG)
        .init();

    // Initialize Leptos
    let conf = get_configuration(None).unwrap();
    let addr = conf.leptos_options.site_addr;
    let leptos_options = conf.leptos_options;
    let routes = generate_route_list(App);

    // Initialize sessions
    let session_store = MemoryStore::default();
    let session_layer = SessionManagerLayer::new(session_store)
        .with_secure(false)
        .with_expiry(Expiry::OnInactivity(Duration::minutes(10)));

    // Initialize Shield
    let storage = MemoryStorage::new();
    let shield = Shield::new(
        storage.clone(),
        vec![
            Arc::new(EmailMethod::new(
                EmailOptions::builder()
                    .secret("secret")
                    .sender(TracingSender)
                    .build(),
                storage.clone(),
            )),
            Arc::new(
                OidcMethod::new(storage).with_providers([Keycloak::builder(
                    "keycloak",
                    "http://localhost:18080/realms/Shield",
                    "client1",
                )
                .client_secret("xcpQsaGbRILTljPtX4npjmYMBjKrariJ")
                .redirect_url(format!(
                    "http://localhost:{}/api/auth/oidc/sign-in-callback/keycloak",
                    addr.port()
                ))
                .build()]),
            ),
        ],
        ShieldOptions::default(),
    )
    .unwrap();
    let shield_layer = ShieldLayer::new(shield.clone());

    // Initialize router
    let router = Router::new()
        .route("/api/protected", get(async || "Protected"))
        .route_layer(from_fn(auth_required::<User>))
        .nest("/api/auth", AuthRoutes::new(shield).router())
        .leptos_routes_with_context(
            &leptos_options,
            routes,
            move || {
                provide_axum_integration::<User>();
                provide_context(BootstrapLeptosStyle::default().context());
            },
            {
                let leptos_options = leptos_options.clone();
                move || shell(leptos_options.clone())
            },
        )
        .fallback(leptos_axum::file_and_error_handler(shell))
        .with_state(leptos_options)
        .layer(shield_layer)
        .layer(session_layer);

    // Start app
    info!("listening on http://{}", &addr);
    let listener = TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, router.into_make_service())
        .await
        .unwrap();
}

#[cfg(not(feature = "ssr"))]
pub fn main() {}
