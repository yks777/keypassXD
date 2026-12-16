//! Integrações nativas (Fase 1): SSH Agent, Secret Service e Hardware Keys.
//!
//! Todos os módulos são mantidos atrás de feature flags (`ssh-agent`,
//! `secret-service`, `hardware-keys`, `phase-1`) para que o projeto compile
//! normalmente sem elas. O frontend nunca acessa dispositivos USB, sockets SSH
//! ou D-Bus diretamente; tudo passa pelos comandos Tauri aqui expostos.

#[cfg(feature = "ssh-agent")]
pub mod ssh;

#[cfg(feature = "secret-service")]
pub mod secret_service;

#[cfg(feature = "hardware-keys")]
pub mod hardware_keys;

mod security;

pub mod commands;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub enum IntegrationStatus {
    #[default]
    Disabled,
    Enabled,
    Available,
    Unavailable,
    Error,
}

impl IntegrationStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            IntegrationStatus::Disabled => "disabled",
            IntegrationStatus::Enabled => "enabled",
            IntegrationStatus::Available => "available",
            IntegrationStatus::Unavailable => "unavailable",
            IntegrationStatus::Error => "error",
        }
    }
}
