//! Read-only Analytics domain crate (`KPI`, `aging`, `customer_health`).
//! Reuses `suite_core::analytics`. Strictly `wasm32`-clean.

use serde::{Deserialize, Serialize};

pub use suite_core::analytics as core_analytics;

/// Cross-domain executive summary KPIs spanning CRM, Catalog, and Billing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalyticsSummary {
    pub total_contacts: i64,
    pub total_products: i64,
    pub total_invoices: i64,
    pub total_payments: i64,
    pub gross_sales: f64,
    pub total_collected: f64,
    pub total_credit_notes: f64,
    pub total_opening_balance: f64,
    pub total_outstanding_due: f64,
}
