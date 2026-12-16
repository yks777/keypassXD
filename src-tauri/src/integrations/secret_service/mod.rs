//! Integração com o padrão Secret Service (Linux, D-Bus).
//! Aberto apenas quando a feature `secret-service` está habilitada.

mod collection;
mod errors;
mod item;
mod permissions;
mod prompt;
mod session;
mod service;

pub use collection::Collection;
pub use collection::CollectionHandle;
pub use errors::SecretServiceError;
pub use item::SecretItem;
pub use permissions::AppPermission;
pub use permissions::PermissionStore;
pub use prompt::PendingPrompt;
pub use prompt::PromptManager;
pub use service::{DBUS_SERVICE_NAME, DBUS_SERVICE_PATH, SecretService};
pub use session::ClientSession;
pub use session::SessionManager;
