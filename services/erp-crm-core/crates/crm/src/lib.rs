//! CRM domain crate (`contacts`, access scoping). Strictly `wasm32`-clean.

use erp_shared_kernel::DomainError;
use serde::{Deserialize, Serialize};

/// Minimal cross-module read projection exposed to `erp_billing` and `erp_analytics`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactSummary {
    pub id: String,
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub gstin: Option<String>,
}

/// Full contact record returned by `/api/v1/contacts`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContactRecord {
    pub id: i64,
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub gstin: Option<String>,
    pub licence_no: Option<String>,
    pub pan: Option<String>,
    pub opening_balance: f64,
    pub exclude_from_stats: bool,
    pub disable_duplex_export: bool,
    pub notes: Option<String>,
    pub transport_preference: Option<String>,
    #[serde(rename = "type")]
    pub contact_type: String,
    pub active: String,
    pub ledger_token: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Input payload validated before creating a contact.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactInput {
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub gstin: Option<String>,
    pub licence_no: Option<String>,
    pub pan: Option<String>,
    #[serde(default)]
    pub opening_balance: f64,
    #[serde(default)]
    pub exclude_from_stats: bool,
    #[serde(default)]
    pub disable_duplex_export: bool,
    pub notes: Option<String>,
    pub transport_preference: Option<String>,
    #[serde(rename = "type")]
    pub contact_type: Option<String>,
}

/// Partial update payload for `PUT /api/v1/contacts/:id`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContactUpdate {
    pub name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub gstin: Option<String>,
    pub licence_no: Option<String>,
    pub pan: Option<String>,
    pub opening_balance: Option<f64>,
    pub exclude_from_stats: Option<bool>,
    pub disable_duplex_export: Option<bool>,
    pub notes: Option<String>,
    pub transport_preference: Option<String>,
    #[serde(rename = "type")]
    pub contact_type: Option<String>,
    pub active: Option<String>,
}

/// Validates a contact input without requiring any DB or runtime.
pub fn validate_contact(input: &ContactInput) -> Result<(), DomainError> {
    if input.name.trim().is_empty() {
        return Err(DomainError::validation("Contact name is required"));
    }
    if let Some(email) = &input.email {
        let trimmed = email.trim();
        if !trimmed.is_empty() && !trimmed.contains('@') {
            return Err(DomainError::validation("Invalid contact email format"));
        }
    }
    Ok(())
}

/// Validates a partial contact update payload.
pub fn validate_contact_update(update: &ContactUpdate) -> Result<(), DomainError> {
    if let Some(name) = &update.name {
        if name.trim().is_empty() {
            return Err(DomainError::validation("Contact name cannot be empty"));
        }
    }
    if let Some(email) = &update.email {
        let trimmed = email.trim();
        if !trimmed.is_empty() && !trimmed.contains('@') {
            return Err(DomainError::validation("Invalid contact email format"));
        }
    }
    Ok(())
}

/// Read-only port implemented by the server DB adapter; prevents other crates from mutating CRM tables.
pub trait CrmReader {
    fn get_contact_summary(&self, contact_id: &str) -> Result<Option<ContactSummary>, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_input(name: &str, email: Option<&str>) -> ContactInput {
        ContactInput {
            name: name.to_string(),
            email: email.map(str::to_string),
            phone: Some("+91-9000000000".to_string()),
            address: None,
            gstin: None,
            licence_no: None,
            pan: None,
            opening_balance: 0.0,
            exclude_from_stats: false,
            disable_duplex_export: false,
            notes: None,
            transport_preference: None,
            contact_type: Some("Customer".to_string()),
        }
    }

    #[test]
    fn rejects_blank_contact_name() {
        let err = validate_contact(&base_input("   ", None)).unwrap_err();
        assert_eq!(err.code, "VALIDATION_ERROR");
    }

    #[test]
    fn accepts_valid_contact() {
        assert!(validate_contact(&base_input("Acme Pharma", Some("billing@acme.example"))).is_ok());
    }

    #[test]
    fn rejects_invalid_email_on_update() {
        let err = validate_contact_update(&ContactUpdate {
            email: Some("not-an-email".to_string()),
            ..Default::default()
        })
        .unwrap_err();
        assert_eq!(err.code, "VALIDATION_ERROR");
    }
}
