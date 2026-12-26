//! Shared `wasm32`-clean primitives for the ERP+CRM modular monolith.

use serde::{Deserialize, Serialize};

/// Canonical API version exposed by the headless backend.
pub const API_VERSION: &str = "v1";

/// Tenant identifier for multi-tenant isolation.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TenantId(pub String);

impl TenantId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Monetary amount stored in minor units (e.g., paise / cents) to avoid float drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Money {
    pub minor_units: i64,
}

impl Money {
    pub const ZERO: Self = Self { minor_units: 0 };

    pub fn from_minor(minor_units: i64) -> Self {
        Self { minor_units }
    }

    pub fn checked_add(self, rhs: Self) -> Option<Self> {
        self.minor_units
            .checked_add(rhs.minor_units)
            .map(|minor_units| Self { minor_units })
    }
}

/// Canonical error envelope shared by HTTP handlers and WASM/FFI bridges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainError {
    pub code: String,
    pub message: String,
}

impl DomainError {
    pub fn validation(message: impl Into<String>) -> Self {
        Self {
            code: "VALIDATION_ERROR".to_string(),
            message: message.into(),
        }
    }

    pub fn not_found(entity: impl Into<String>) -> Self {
        Self {
            code: "NOT_FOUND".to_string(),
            message: format!("{} not found", entity.into()),
        }
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self {
            code: "FORBIDDEN".to_string(),
            message: message.into(),
        }
    }
}

/// Cross-module domain events emitted inside the modular monolith.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DomainEvent {
    ContactUpdated { contact_id: String },
    ProductStockChanged { product_id: String, batch_id: Option<String> },
    OrderCreated { order_id: String },
    InvoiceIssued { invoice_id: String, contact_id: String },
    InvoicePaid { invoice_id: String, amount_minor: i64 },
    ManufacturingBatchCompleted { bmr_id: String },
}

/// Standard JSON response envelope for `/api/v1/*`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiEnvelope<T> {
    pub ok: bool,
    pub data: T,
}

impl<T> ApiEnvelope<T> {
    pub fn ok(data: T) -> Self {
        Self { ok: true, data }
    }
}
