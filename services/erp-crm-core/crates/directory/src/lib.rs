//! Directory & Compliance domain crate (`staff`, `licenses`, `deadlines`, `vault_docs`).
//! Replaces the mixed ESM/CJS `departments/compliance` handler with clean typed models.

use erp_shared_kernel::DomainError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaffRecord {
    pub id: i64,
    pub emp_code: String,
    pub full_name: String,
    pub department: String,
    pub designation: String,
    pub role_type: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub status: String,
    pub is_authorized_signatory: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StaffMemberInput {
    pub emp_code: String,
    pub full_name: String,
    pub department: Option<String>,
    pub designation: Option<String>,
    pub role_type: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    #[serde(default)]
    pub is_authorized_signatory: bool,
}

pub fn validate_staff_member(input: &StaffMemberInput) -> Result<(), DomainError> {
    if input.emp_code.trim().is_empty() {
        return Err(DomainError::validation("Employee code is required"));
    }
    if input.full_name.trim().is_empty() {
        return Err(DomainError::validation("Staff full name is required"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_emp_code() {
        assert_eq!(
            validate_staff_member(&StaffMemberInput {
                emp_code: " ".to_string(),
                full_name: "Dr. Rao".to_string(),
                department: None,
                designation: None,
                role_type: None,
                phone: None,
                email: None,
                is_authorized_signatory: false,
            })
            .unwrap_err()
            .code,
            "VALIDATION_ERROR"
        );
    }
}
