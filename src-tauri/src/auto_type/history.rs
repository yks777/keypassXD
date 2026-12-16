//! Histórico opcional de operações de Auto-Type (auditoria).

use serde::{Deserialize, Serialize};
use std::time::SystemTime;

/// Registro de uma operação de Auto-Type (sem segredos).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoTypeRecord {
    pub timestamp: String,
    pub app_name: String,
    pub entry_id: String,
    pub entry_title: String,
    pub result: OperationResult,
    pub method: ExecutionMethod,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationResult {
    Success,
    Cancelled,
    Failed,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionMethod {
    Manual,
    Assisted,
    Automatic,
}

/// Loja de histórico em memória com retenção limitada.
#[derive(Debug, Clone)]
pub struct HistoryStore {
    records: Vec<AutoTypeRecord>,
    max_records: usize,
    enabled: bool,
}

impl Default for HistoryStore {
    fn default() -> Self {
        Self {
            records: Vec::new(),
            max_records: 1000,
            enabled: false,
        }
    }
}

impl HistoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn add(&mut self, record: AutoTypeRecord) {
        if !self.enabled {
            return;
        }
        self.records.push(record);
        if self.records.len() > self.max_records {
            self.records.drain(..=self.records.len() - self.max_records - 1);
        }
    }

    pub fn list(&self) -> Vec<AutoTypeRecord> {
        self.records.clone()
    }

    pub fn clear(&mut self) {
        self.records.clear();
    }

    pub fn count(&self) -> usize {
        self.records.len()
    }
}
