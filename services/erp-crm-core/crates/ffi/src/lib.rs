//! Offline-first, OS-independent WASM facade bundling all pure ERP+CRM domain crates.

pub use erp_analytics as analytics;
pub use erp_billing as billing;
pub use erp_catalog as catalog;
pub use erp_crm as crm;
pub use erp_directory as directory;
pub use erp_documents as documents;
pub use erp_manufacturing as manufacturing;
pub use erp_settings as settings;
pub use erp_shared_kernel as shared_kernel;

use erp_shared_kernel::DomainError;
use serde::de::DeserializeOwned;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct CoreCapabilities {
    pub api_version: &'static str,
    pub crate_version: &'static str,
    pub offline_wasm: bool,
    pub domains: &'static [&'static str],
    pub validators: &'static [&'static str],
}

/// Returns JSON metadata describing all pure domain modules packaged into this WASM build.
pub fn capabilities_json() -> String {
    let caps = CoreCapabilities {
        api_version: erp_shared_kernel::API_VERSION,
        crate_version: env!("CARGO_PKG_VERSION"),
        offline_wasm: true,
        domains: &[
            "shared-kernel",
            "crm",
            "catalog",
            "billing",
            "manufacturing",
            "directory",
            "analytics",
            "settings",
            "documents",
        ],
        validators: &[
            "contact",
            "category",
            "product",
            "invoice",
            "payment",
            "raw_material",
            "staff",
            "setting",
        ],
    };
    serde_json::to_string(&caps).unwrap_or_else(|_| "{}".to_string())
}

fn dispatch_validate<T: DeserializeOwned>(
    input_json: &str,
    validate: fn(&T) -> Result<(), DomainError>,
) -> String {
    match serde_json::from_str::<T>(input_json) {
        Ok(input) => match validate(&input) {
            Ok(()) => r#"{"ok":true}"#.to_string(),
            Err(err) => serde_json::to_string(&serde_json::json!({
                "ok": false,
                "error": err,
            }))
            .unwrap_or_else(|_| r#"{"ok":false}"#.to_string()),
        },
        Err(e) => serde_json::to_string(&serde_json::json!({
            "ok": false,
            "error": { "code": "INVALID_JSON", "message": e.to_string() },
        }))
        .unwrap_or_else(|_| r#"{"ok":false}"#.to_string()),
    }
}

pub fn validate_contact_json(input_json: &str) -> String {
    dispatch_validate(input_json, erp_crm::validate_contact)
}

pub fn validate_category_json(input_json: &str) -> String {
    dispatch_validate(input_json, erp_catalog::validate_category)
}

pub fn validate_product_json(input_json: &str) -> String {
    dispatch_validate(input_json, erp_catalog::validate_product)
}

pub fn validate_invoice_json(input_json: &str) -> String {
    dispatch_validate(input_json, erp_billing::validate_invoice)
}

pub fn validate_payment_json(input_json: &str) -> String {
    dispatch_validate(input_json, erp_billing::validate_payment)
}

pub fn validate_raw_material_json(input_json: &str) -> String {
    dispatch_validate(input_json, erp_manufacturing::validate_raw_material)
}

pub fn validate_staff_json(input_json: &str) -> String {
    dispatch_validate(input_json, erp_directory::validate_staff_member)
}

pub fn validate_setting_json(input_json: &str) -> String {
    dispatch_validate(input_json, erp_settings::validate_setting)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_lists_all_business_domains() {
        let json = capabilities_json();
        assert!(json.contains("\"offline_wasm\":true"));
        assert!(json.contains("\"crm\""));
        assert!(json.contains("\"billing\""));
        assert!(json.contains("\"catalog\""));
        assert!(json.contains("\"analytics\""));
        assert!(json.contains("\"manufacturing\""));
        assert!(json.contains("\"directory\""));
        assert!(json.contains("\"settings\""));
        assert!(!json.contains("wallpaper"));
        assert!(!json.contains("notes"));
    }

    #[test]
    fn offline_validators_roundtrip_all_domains() {
        assert_eq!(
            validate_contact_json(r#"{"name":"Acme Corp","email":"ops@acme.com"}"#),
            r#"{"ok":true}"#
        );
        assert!(validate_contact_json(r#"{"name":""}"#).contains("VALIDATION_ERROR"));
        assert_eq!(
            validate_category_json(r#"{"name":"Churna"}"#),
            r#"{"ok":true}"#
        );
        assert_eq!(
            validate_product_json(r#"{"name":"Triphala","category_id":1}"#),
            r#"{"ok":true}"#
        );
        assert_eq!(
            validate_invoice_json(r#"{"customer_id":1,"invoice_no":"INV-1","grand_total":100.0}"#),
            r#"{"ok":true}"#
        );
        assert_eq!(
            validate_payment_json(r#"{"customer_id":1,"type":"PAYMENT","amount":50.0}"#),
            r#"{"ok":true}"#
        );
        assert_eq!(
            validate_raw_material_json(r#"{"name":"Neem","current_stock":10.0}"#),
            r#"{"ok":true}"#
        );
        assert_eq!(
            validate_staff_json(r#"{"emp_code":"E-1","full_name":"Dr. Rao"}"#),
            r#"{"ok":true}"#
        );
        assert!(
            validate_setting_json(r#"{"setting_key":"dock_auto_hide","setting_value":"true"}"#)
                .contains("VALIDATION_ERROR")
        );
    }
}
