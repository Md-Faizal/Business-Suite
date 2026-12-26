//! Idempotent setup-data seeder for fresh ERP+CRM installations.
//! Uses `INSERT OR IGNORE` / upsert so running multiple times is always safe and non-destructive.
//! Contains ONLY generic business/catalog/compliance setup defaults — zero customer data or secrets.

use erp_shared_kernel::DomainError;
use serde::Serialize;

use crate::db::Database;

#[derive(Debug, Serialize)]
pub struct SeedReport {
    pub categories_seeded: usize,
    pub settings_seeded: usize,
    pub raw_materials_seeded: usize,
    pub deadlines_seeded: usize,
    pub formulas_seeded: usize,
}

const DEFAULT_CATEGORIES: &[(&str, &str)] = &[
    ("Churna", "Herbal Powder Formulation"),
    ("Avaleha", "Herbal Jam / Electuary"),
    ("Asava / Arishta", "Fermented Herbal Formulation"),
    ("Taila", "Medicated Herbal Oil"),
    ("Vati / Gutika", "Herbal Tablets / Pills"),
    ("Syrup", "Liquid Herbal Syrup"),
    ("Packaging", "Bottles, Labels & Cartons"),
];

const DEFAULT_SETTINGS: &[(&str, &str, &str)] = &[
    ("company_currency", "INR", "string"),
    ("fiscal_year_start_month", "4", "number"),
    ("default_hsn_code", "30049011", "string"),
    ("tax_regime", "GST", "string"),
    ("invoice_prefix", "INV", "string"),
    ("estimate_prefix", "EST", "string"),
    ("order_prefix", "ORD", "string"),
    ("auth_provider", "nexus-central-auth", "string"),
    ("offline_wasm_enabled", "true", "boolean"),
];

const DEFAULT_RAW_MATERIALS: &[(&str, &str, &str, f64, &str)] = &[
    ("Ashwagandha Root", "Botanical Herb", "KG", 25.0, "1211"),
    ("Triphala Blend", "Botanical Herb", "KG", 40.0, "1211"),
    ("Haritaki Fruit", "Botanical Herb", "KG", 20.0, "1211"),
    ("Sesame Oil (Til Taila)", "Base Oil", "LTR", 50.0, "1515"),
    ("Honey (Madhu)", "Excipient", "KG", 30.0, "0409"),
    ("PET Bottle 200ml", "Packaging", "PCS", 500.0, "3923"),
];

const DEFAULT_DEADLINES: &[(&str, &str, &str)] = &[
    ("Monthly GSTR-1 Filing", "2027-01-11", "Sales invoice summary return"),
    ("Monthly GSTR-3B Filing", "2027-01-20", "Monthly GST tax settlement"),
    ("Quarterly TDS Return", "2027-01-31", "TDS compliance filing"),
    ("Annual AYUSH GMP Review", "2027-03-31", "Facility & BMR audit readiness"),
];

const DEFAULT_FORMULAS: &[(&str, f64, &str, &str)] = &[
    ("Triphala Churna Master", 100.0, "KG", "Standard 1:1:1 Amla/Haritaki/Bibhitaki base formula"),
    ("Ashwagandha Churna Master", 50.0, "KG", "Fine mesh sieved root powder base formula"),
];

pub fn seed_defaults(db: &Database) -> Result<SeedReport, DomainError> {
    let mut categories_seeded = 0;
    for &(name, meaning) in DEFAULT_CATEGORIES {
        if db.seed_category_ignore(name, meaning)? {
            categories_seeded += 1;
        }
    }

    let mut settings_seeded = 0;
    for &(key, val, stype) in DEFAULT_SETTINGS {
        if db.seed_setting_ignore(key, val, stype)? {
            settings_seeded += 1;
        }
    }

    let mut raw_materials_seeded = 0;
    for &(name, mtype, uom, reorder, hsn) in DEFAULT_RAW_MATERIALS {
        if db.seed_raw_material_ignore(name, mtype, uom, reorder, hsn)? {
            raw_materials_seeded += 1;
        }
    }

    let mut deadlines_seeded = 0;
    for &(title, due_date, notes) in DEFAULT_DEADLINES {
        if db.seed_deadline_ignore(title, due_date, notes)? {
            deadlines_seeded += 1;
        }
    }

    let mut formulas_seeded = 0;
    for &(name, batch_size, uom, notes) in DEFAULT_FORMULAS {
        if db.seed_formula_ignore(name, batch_size, uom, notes)? {
            formulas_seeded += 1;
        }
    }

    Ok(SeedReport {
        categories_seeded,
        settings_seeded,
        raw_materials_seeded,
        deadlines_seeded,
        formulas_seeded,
    })
}
