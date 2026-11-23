use physics_studio_rust::{
    api::{AppState, app_router},
    config::AppConfig,
};

#[tokio::main]
async fn main() {
    let config = AppConfig::from_env();
    let address = format!("127.0.0.1:{}", config.port);
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .expect("bind local server");
    println!("Physics Studio Rust: http://{address}");
    axum::serve(listener, app_router(AppState::new(config)))
        .await
        .expect("serve application");
}
