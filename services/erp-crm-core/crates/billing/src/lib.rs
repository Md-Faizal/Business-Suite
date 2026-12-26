//! Billing & Sales domain crate (`estimates`, `orders`, `invoices`, `payments`, `ledger`).
//! Reuses `suite_core::finance` and `suite_core::sales`. Strictly `wasm32`-clean.

use erp_catalog::ProductSummary;
use erp_crm::ContactSummary;
use erp_shared_kernel::{DomainError, Money};
use serde::{Deserialize, Serialize};

pub use suite_core::finance as core_finance;
pub use suite_core::sales as core_sales;

/// Explicit cross-domain invoice header referencing read projections from CRM & Catalog.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceDraftHeader {
    pub contact: ContactSummary,
    pub items: Vec<ProductSummary>,
    pub total: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvoiceRecord {
    pub id: i64,
    pub customer_id: i64,
    pub invoice_no: String,
    pub invoice_date: Option<String>,
    pub due_date: Option<String>,
    pub total_amount: f64,
    pub total_discount: f64,
    pub total_gst: f64,
    pub round_off: f64,
    pub grand_total: f64,
    pub previous_due: f64,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceInput {
    pub customer_id: i64,
    pub invoice_no: String,
    pub invoice_date: Option<String>,
    pub due_date: Option<String>,
    #[serde(default)]
    pub total_amount: f64,
    #[serde(default)]
    pub total_discount: f64,
    #[serde(default)]
    pub total_gst: f64,
    #[serde(default)]
    pub round_off: f64,
    pub grand_total: f64,
    #[serde(default)]
    pub previous_due: f64,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaymentRecord {
    pub id: i64,
    pub customer_id: i64,
    #[serde(rename = "type")]
    pub payment_type: String,
    pub amount: f64,
    pub credit_amount: f64,
    pub reason: Option<String>,
    pub payment_medium: Option<String>,
    pub reference_number: Option<String>,
    pub payment_date: Option<String>,
    pub invoice_id: Option<i64>,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentInput {
    pub customer_id: i64,
    #[serde(rename = "type")]
    pub payment_type: Option<String>,
    #[serde(default)]
    pub amount: f64,
    #[serde(default)]
    pub credit_amount: f64,
    pub reason: Option<String>,
    pub payment_medium: Option<String>,
    pub reference_number: Option<String>,
    pub payment_date: Option<String>,
    pub invoice_id: Option<i64>,
    pub notes: Option<String>,
}

/// Validates invoice creation input without requiring any DB or runtime.
pub fn validate_invoice(input: &InvoiceInput) -> Result<(), DomainError> {
    if input.customer_id <= 0 {
        return Err(DomainError::validation("Valid customer_id is required"));
    }
    if input.invoice_no.trim().is_empty() {
        return Err(DomainError::validation("invoice_no is required"));
    }
    if input.grand_total < 0.0 {
        return Err(DomainError::validation("grand_total cannot be negative"));
    }
    Ok(())
}

/// Validates payment or credit-note input without requiring any DB or runtime.
pub fn validate_payment(input: &PaymentInput) -> Result<(), DomainError> {
    if input.customer_id <= 0 {
        return Err(DomainError::validation("Valid customer_id is required"));
    }
    let kind = input.payment_type.as_deref().unwrap_or("PAYMENT");
    if kind != "PAYMENT" && kind != "CREDIT_NOTE" {
        return Err(DomainError::validation(
            "type must be PAYMENT or CREDIT_NOTE",
        ));
    }
    if kind == "PAYMENT" && input.amount <= 0.0 {
        return Err(DomainError::validation(
            "PAYMENT amount must be greater than zero",
        ));
    }
    if kind == "CREDIT_NOTE" && input.credit_amount <= 0.0 {
        return Err(DomainError::validation(
            "CREDIT_NOTE credit_amount must be greater than zero",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_invoice_number() {
        assert_eq!(
            validate_invoice(&InvoiceInput {
                customer_id: 1,
                invoice_no: " ".to_string(),
                invoice_date: None,
                due_date: None,
                total_amount: 100.0,
                total_discount: 0.0,
                total_gst: 12.0,
                round_off: 0.0,
                grand_total: 112.0,
                previous_due: 0.0,
                notes: None,
            })
            .unwrap_err()
            .code,
            "VALIDATION_ERROR"
        );
    }

    #[test]
    fn rejects_invalid_payment_type() {
        assert_eq!(
            validate_payment(&PaymentInput {
                customer_id: 1,
                payment_type: Some("UNKNOWN".to_string()),
                amount: 100.0,
                credit_amount: 0.0,
                reason: None,
                payment_medium: None,
                reference_number: None,
                payment_date: None,
                invoice_id: None,
                notes: None,
            })
            .unwrap_err()
            .code,
            "VALIDATION_ERROR"
        );
    }
}
