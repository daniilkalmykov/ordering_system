use axum::Router;
use tokio::net::TcpListener;

pub async fn run_server(listener: TcpListener, router: Router) -> std::io::Result<()> {
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await
}

async fn shutdown_signal() {
    match wait_for_signal().await {
        Ok(signal) => {
            tracing::info!(signal, "Shutdown signal received");
        }
        Err(error) => {
            tracing::error!(%error, "Failed to listen for shutdown signal");
        }
    }
}

async fn wait_for_signal() -> std::io::Result<&'static str> {
    let ctrl_c = tokio::signal::ctrl_c();

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};

        let mut stream = signal(SignalKind::terminate())?;
        stream.recv().await;
        Ok::<(), std::io::Error>(())
    };

    #[cfg(not(unix))]
    let terminate = async {
        std::future::pending::<()>().await;
        Ok::<(), std::io::Error>(())
    };

    tokio::select! {
        res = ctrl_c => {
            res?;
            Ok("SIGINT")
        }
        res = terminate => {
            res?;
            Ok("SIGTERM")
        }
    }
}
