use physics_studio_rust::{
    api::{AppState, app_router},
    config::AppConfig,
};

#[tokio::main]
async fn main() {
    let config = AppConfig::from_env();
    let address = format!("127.0.0.1:{}", config.port);
    let listener = match tokio::net::TcpListener::bind(&address).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!(
                "Không mở được {address}: {error}. Có thể Physics Studio đã chạy ở terminal khác. Hãy dừng bản đó trước khi chạy lại."
            );
            std::process::exit(1);
        }
    };
    println!("Physics Studio Rust: http://{address}");
    if let Err(error) = axum::serve(listener, app_router(AppState::new(config))).await {
        eprintln!("Physics Studio server error: {error}");
        std::process::exit(1);
    }
}
