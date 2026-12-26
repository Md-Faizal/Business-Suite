//! Manufacturing domain crate (`raw_materials`, `formulas`, `bmr`, `purchase_orders`).
//! Reuses `suite_core::manufacturing`. Strictly `wasm32`-clean.

use erp_shared_kernel::DomainError;
use serde::{Deserialize, Serialize};

pub use suite_core::manufacturing as core_manufacturing;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatchStatus {
    Planned,
    InProgress,
    Completed,
    Quarantined,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RawMaterialRecord {
    pub id: i64,
    pub name: String,
    pub odia_name: Option<String>,
    #[serde(rename = "type")]
    pub material_type: String,
    pub uom: String,
    pub current_stock: f64,
    pub reorder_level: f64,
    pub storage_location: String,
    pub hsn_code: String,
    pub shelf_life_months: i64,
    pub is_active: bool,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawMaterialInput {
    pub name: String,
    pub odia_name: Option<String>,
    #[serde(rename = "type")]
    pub material_type: Option<String>,
    pub uom: Option<String>,
    #[serde(default)]
    pub current_stock: f64,
    pub reorder_level: Option<f64>,
    pub storage_location: Option<String>,
    pub hsn_code: Option<String>,
    pub shelf_life_months: Option<i64>,
    pub notes: Option<String>,
}

pub fn validate_raw_material(input: &RawMaterialInput) -> Result<(), DomainError> {
    if input.name.trim().is_empty() {
        return Err(DomainError::validation("Raw material name is required"));
    }
    if input.current_stock < 0.0 {
        return Err(DomainError::validation("current_stock cannot be negative"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_negative_stock() {
        assert_eq!(
            validate_raw_material(&RawMaterialInput {
                name: "Ashwagandha Root".to_string(),
                odia_name: None,
                material_type: None,
                uom: None,
                current_stock: -1.0,
                reorder_level: None,
                storage_location: None,
                hsn_code: None,
                shelf_life_months: None,
                notes: None,
            })
            .unwrap_err()
            .code,
            "VALIDATION_ERROR"
        );
    }
}
