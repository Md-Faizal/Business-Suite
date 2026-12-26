//! Business/Tenant Settings crate.
//! Intentionally excludes ALL MacOS shell preferences (dock, wallpaper, glass) and Docker cluster ops.

use erp_shared_kernel::DomainError;
use serde::{Deserialize, Serialize};

const FORBIDDEN_SHELL_PREFIXES: &[&str] = &["dock_", "tint_wallpaper", "wallpaper_", "liquid_glass", "desktop_", "docker_"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TenantBusinessSettings {
    pub company_name: String,
    pub currency_code: String,
    pub tax_registration_id: Option<String>,
    pub fiscal_year_start_month: u8,
}

impl Default for TenantBusinessSettings {
    fn default() -> Self {
        Self {
            company_name: String::new(),
            currency_code: "INR".to_string(),
            tax_registration_id: None,
            fiscal_year_start_month: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingRecord {
    pub setting_key: String,
    pub setting_value: String,
    pub setting_type: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingInput {
    pub setting_key: String,
    pub setting_value: String,
    pub setting_type: Option<String>,
}

/// Validates business-only settings keys and rejects shell/infra keys.
pub fn validate_setting(input: &SettingInput) -> Result<(), DomainError> {
    let key = input.setting_key.trim().to_ascii_lowercase();
    if key.is_empty() {
        return Err(DomainError::validation("setting_key is required"));
    }
    if FORBIDDEN_SHELL_PREFIXES
        .iter()
        .any(|prefix| key.starts_with(prefix))
    {
        return Err(DomainError::validation(
            "Shell/UI or Docker keys are not allowed in ERP+CRM business settings",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_shell_and_docker_keys() {
        assert!(validate_setting(&SettingInput {
            setting_key: "dock_auto_hide".to_string(),
            setting_value: "true".to_string(),
            setting_type: Some("boolean".to_string()),
        })
        .is_err());

        assert!(validate_setting(&SettingInput {
            setting_key: "docker_cluster_mode".to_string(),
            setting_value: "ha".to_string(),
            setting_type: None,
        })
        .is_err());
    }

    #[test]
    fn accepts_business_setting_key() {
        assert!(validate_setting(&SettingInput {
            setting_key: "company_currency".to_string(),
            setting_value: "INR".to_string(),
            setting_type: Some("string".to_string()),
        })
        .is_ok());
    }
}
