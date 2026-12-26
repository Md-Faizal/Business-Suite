//! Catalog & Inventory domain crate (`categories`, `products`, `batches`, `variants`).
//! Reuses `suite_core::catalog` and `suite_core::inventory`. Strictly `wasm32`-clean.

use erp_shared_kernel::DomainError;
use serde::{Deserialize, Serialize};

pub use suite_core::catalog as core_catalog;
pub use suite_core::inventory as core_inventory;

/// Read-only product projection exposed to `erp_billing` and `erp_analytics`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductSummary {
    pub id: String,
    pub sku: String,
    pub name: String,
    pub hsn_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryRecord {
    pub id: i64,
    pub name: String,
    pub english_meaning: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryInput {
    pub name: String,
    pub english_meaning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductRecord {
    pub id: i64,
    pub name: String,
    pub odia_name: Option<String>,
    pub category_id: i64,
    pub classification: Option<String>,
    pub hsn_code: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductInput {
    pub name: String,
    pub odia_name: Option<String>,
    pub category_id: i64,
    pub classification: Option<String>,
    pub hsn_code: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProductUpdate {
    pub name: Option<String>,
    pub odia_name: Option<String>,
    pub category_id: Option<i64>,
    pub classification: Option<String>,
    pub hsn_code: Option<String>,
}

/// Validates category input without requiring any DB or runtime.
pub fn validate_category(input: &CategoryInput) -> Result<(), DomainError> {
    if input.name.trim().is_empty() {
        return Err(DomainError::validation("Category name is required"));
    }
    Ok(())
}

/// Validates product creation input without requiring any DB or runtime.
pub fn validate_product(input: &ProductInput) -> Result<(), DomainError> {
    if input.name.trim().is_empty() {
        return Err(DomainError::validation("Product name is required"));
    }
    if input.category_id <= 0 {
        return Err(DomainError::validation("Valid category_id is required"));
    }
    Ok(())
}

/// Validates partial product updates.
pub fn validate_product_update(update: &ProductUpdate) -> Result<(), DomainError> {
    if let Some(name) = &update.name {
        if name.trim().is_empty() {
            return Err(DomainError::validation("Product name cannot be empty"));
        }
    }
    if let Some(cat_id) = update.category_id {
        if cat_id <= 0 {
            return Err(DomainError::validation("category_id must be positive"));
        }
    }
    Ok(())
}

/// Read-only port implemented by the server DB adapter.
pub trait CatalogReader {
    fn get_product_summary(&self, product_id: &str) -> Result<Option<ProductSummary>, DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_blank_category_name() {
        assert_eq!(
            validate_category(&CategoryInput {
                name: "  ".to_string(),
                english_meaning: None,
            })
            .unwrap_err()
            .code,
            "VALIDATION_ERROR"
        );
    }

    #[test]
    fn rejects_invalid_product_category() {
        assert_eq!(
            validate_product(&ProductInput {
                name: "Chyawanprash".to_string(),
                odia_name: None,
                category_id: 0,
                classification: None,
                hsn_code: None,
            })
            .unwrap_err()
            .code,
            "VALIDATION_ERROR"
        );
    }

    #[test]
    fn accepts_valid_product() {
        assert!(validate_product(&ProductInput {
            name: "Chyawanprash".to_string(),
            odia_name: None,
            category_id: 1,
            classification: Some("Avaleha".to_string()),
            hsn_code: Some("30049011".to_string()),
        })
        .is_ok());
    }
}
