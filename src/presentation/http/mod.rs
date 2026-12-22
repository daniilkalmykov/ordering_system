mod app_state;
pub use app_state::AppState;

mod router;
pub use router::build_router;

mod server;
pub use server::run_server;

mod handlers;

pub(crate) use handlers::health;
pub(crate) use handlers::ready;
