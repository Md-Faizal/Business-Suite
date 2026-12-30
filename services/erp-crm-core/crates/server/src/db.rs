//! SQLite / Turso-compatible DB layer using parameterized SQL exclusively.
//! Preserves the legacy Node.js table and column contract for migration compatibility.

use std::path::Path;
use std::sync::{Arc, Mutex};

use erp_analytics::AnalyticsSummary;
use erp_billing::{InvoiceInput, InvoiceRecord, PaymentInput, PaymentRecord};
use erp_catalog::{CategoryInput, CategoryRecord, ProductInput, ProductRecord, ProductUpdate};
use erp_crm::{ContactInput, ContactRecord, ContactUpdate};
use erp_directory::{StaffMemberInput, StaffRecord};
use erp_manufacturing::{RawMaterialInput, RawMaterialRecord};
use erp_settings::{SettingInput, SettingRecord};
use erp_shared_kernel::DomainError;
use rusqlite::{params, Connection, OptionalExtension};

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    /// Opens a local SQLite database file (or `:memory:` for tests) and runs baseline schema setup.
    pub fn open(database_url: &str) -> Result<Self, String> {
        let path_str = database_url.strip_prefix("file:").unwrap_or(database_url);

        let conn = if path_str == ":memory:" {
            Connection::open_in_memory().map_err(|e| format!("open in-memory db: {e}"))?
        } else {
            let p = Path::new(path_str);
            if let Some(parent) = p.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("create db directory: {e}"))?;
                }
            }
            Connection::open(p).map_err(|e| format!("open sqlite db at {path_str}: {e}"))?
        };

        // WAL mode matches production concurrency expectations.
        let _ = conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;");
        init_schema(&conn).map_err(|e| format!("init schema: {e}"))?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.recalculate_ledgers()
            .map_err(|e| format!("initial ledger reconciliation: {}", e.message))?;
        Ok(db)
    }

    pub fn list_contacts(&self) -> Result<Vec<ContactRecord>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, email, phone, address, gstin, licence_no, pan,
                        COALESCE(opening_balance, 0), COALESCE(exclude_from_stats, 0),
                        COALESCE(disable_duplex_export, 0), notes, transport_preference,
                        COALESCE(type, 'Customer'), COALESCE(active, 'INACTIVE'),
                        ledger_token, COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM contacts
                 ORDER BY name ASC",
            )
            .map_err(db_err)?;

        let rows = stmt
            .query_map([], map_contact_row)
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn get_contact(&self, id: i64) -> Result<Option<ContactRecord>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, email, phone, address, gstin, licence_no, pan,
                        COALESCE(opening_balance, 0), COALESCE(exclude_from_stats, 0),
                        COALESCE(disable_duplex_export, 0), notes, transport_preference,
                        COALESCE(type, 'Customer'), COALESCE(active, 'INACTIVE'),
                        ledger_token, COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM contacts
                 WHERE id = ?1",
            )
            .map_err(db_err)?;

        stmt.query_row(params![id], map_contact_row)
            .optional()
            .map_err(db_err)
    }

    pub fn create_contact(&self, input: &ContactInput) -> Result<ContactRecord, DomainError> {
        let conn = self.lock()?;
        let contact_type = input.contact_type.as_deref().unwrap_or("Customer");
        conn.execute(
            "INSERT INTO contacts (
                name, email, phone, address, gstin, licence_no, pan,
                opening_balance, exclude_from_stats, disable_duplex_export,
                notes, transport_preference, type
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                input.name.trim(),
                input.email.as_deref(),
                input.phone.as_deref(),
                input.address.as_deref(),
                input.gstin.as_deref(),
                input.licence_no.as_deref(),
                input.pan.as_deref(),
                input.opening_balance,
                i32::from(input.exclude_from_stats),
                i32::from(input.disable_duplex_export),
                input.notes.as_deref(),
                input.transport_preference.as_deref(),
                contact_type,
            ],
        )
        .map_err(db_err)?;

        let id = conn.last_insert_rowid();
        drop(conn);
        self.get_contact(id)?
            .ok_or_else(|| DomainError::not_found("Contact"))
    }

    pub fn update_contact(
        &self,
        id: i64,
        update: &ContactUpdate,
    ) -> Result<Option<ContactRecord>, DomainError> {
        let existing = match self.get_contact(id)? {
            Some(c) => c,
            None => return Ok(None),
        };

        let conn = self.lock()?;
        conn.execute(
            "UPDATE contacts
             SET name = ?1, email = ?2, phone = ?3, address = ?4, gstin = ?5,
                 licence_no = ?6, pan = ?7, opening_balance = ?8,
                 exclude_from_stats = ?9, disable_duplex_export = ?10,
                 notes = ?11, transport_preference = ?12, type = ?13,
                 active = ?14, updated_at = CURRENT_TIMESTAMP
             WHERE id = ?15",
            params![
                update.name.as_deref().unwrap_or(&existing.name).trim(),
                update.email.as_deref().or(existing.email.as_deref()),
                update.phone.as_deref().or(existing.phone.as_deref()),
                update.address.as_deref().or(existing.address.as_deref()),
                update.gstin.as_deref().or(existing.gstin.as_deref()),
                update
                    .licence_no
                    .as_deref()
                    .or(existing.licence_no.as_deref()),
                update.pan.as_deref().or(existing.pan.as_deref()),
                update.opening_balance.unwrap_or(existing.opening_balance),
                i32::from(
                    update
                        .exclude_from_stats
                        .unwrap_or(existing.exclude_from_stats)
                ),
                i32::from(
                    update
                        .disable_duplex_export
                        .unwrap_or(existing.disable_duplex_export)
                ),
                update.notes.as_deref().or(existing.notes.as_deref()),
                update
                    .transport_preference
                    .as_deref()
                    .or(existing.transport_preference.as_deref()),
                update
                    .contact_type
                    .as_deref()
                    .unwrap_or(&existing.contact_type),
                update.active.as_deref().unwrap_or(&existing.active),
                id,
            ],
        )
        .map_err(db_err)?;

        drop(conn);
        self.get_contact(id)
    }

    pub fn delete_contact(&self, id: i64) -> Result<bool, DomainError> {
        let conn = self.lock()?;
        let affected = conn
            .execute("DELETE FROM contacts WHERE id = ?1", params![id])
            .map_err(db_err)?;
        Ok(affected > 0)
    }

    pub fn get_customer_ledger(
        &self,
        customer_id: i64,
    ) -> Result<Option<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let row: Option<(i64, String, f64)> = conn
            .query_row(
                "SELECT id, name, COALESCE(opening_balance, 0) FROM contacts WHERE id = ?1",
                params![customer_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?;
        let Some((id, name, opening_balance)) = row else {
            return Ok(None);
        };
        let total_invoices: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(grand_total), 0) FROM invoices WHERE customer_id = ?1",
                params![customer_id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let total_payments: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(amount), 0) FROM payments WHERE customer_id = ?1 AND type = 'PAYMENT'",
                params![customer_id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let total_credit_notes: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(credit_amount), 0) FROM payments WHERE customer_id = ?1 AND type = 'CREDIT_NOTE'",
                params![customer_id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let current_due = opening_balance + total_invoices - total_payments - total_credit_notes;
        Ok(Some(serde_json::json!({
            "customer_id": id,
            "customer_name": name,
            "opening_balance": opening_balance,
            "total_invoices": total_invoices,
            "total_payments": total_payments,
            "total_credit_notes": total_credit_notes,
            "current_due": current_due
        })))
    }

    // ---- Catalog (categories & products) ----

    pub fn list_categories(&self) -> Result<Vec<CategoryRecord>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, english_meaning, COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM categories
                 ORDER BY name ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], map_category_row)
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_category(&self, input: &CategoryInput) -> Result<CategoryRecord, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO categories (name, english_meaning) VALUES (?1, ?2)",
            params![input.name.trim(), input.english_meaning.as_deref()],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        let mut stmt = conn
            .prepare(
                "SELECT id, name, english_meaning, COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM categories
                 WHERE id = ?1",
            )
            .map_err(db_err)?;
        stmt.query_row(params![id], map_category_row)
            .map_err(db_err)
    }

    pub fn get_category(&self, id: i64) -> Result<Option<CategoryRecord>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, english_meaning, COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM categories
                 WHERE id = ?1",
            )
            .map_err(db_err)?;
        stmt.query_row(params![id], map_category_row)
            .optional()
            .map_err(db_err)
    }

    pub fn update_category(
        &self,
        id: i64,
        input: &CategoryInput,
    ) -> Result<Option<CategoryRecord>, DomainError> {
        if self.get_category(id)?.is_none() {
            return Ok(None);
        }
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "UPDATE categories
                 SET name = ?1, english_meaning = ?2, updated_at = CURRENT_TIMESTAMP
                 WHERE id = ?3",
                params![input.name.trim(), input.english_meaning.as_deref(), id],
            )
            .map_err(db_err)?;
        drop(conn);
        if affected == 0 {
            Ok(None)
        } else {
            self.get_category(id)
        }
    }

    pub fn delete_category(&self, id: i64) -> Result<bool, DomainError> {
        let conn = self.lock()?;
        let in_use: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM products WHERE category_id = ?1",
                params![id],
                |row| row.get(0),
            )
            .map_err(db_err)?;
        if in_use > 0 {
            return Err(DomainError::validation(
                "Cannot delete category that is in use by products",
            ));
        }
        let affected = conn
            .execute("DELETE FROM categories WHERE id = ?1", params![id])
            .map_err(db_err)?;
        Ok(affected > 0)
    }

    pub fn list_products(&self) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT p.id, p.name, p.odia_name, p.category_id, p.classification,
                        COALESCE(p.hsn_code, '30049011'), COALESCE(p.created_at, ''),
                        COALESCE(p.updated_at, ''), COALESCE(c.name, 'Uncategorized')
                 FROM products p
                 LEFT JOIN categories c ON c.id = p.category_id
                 ORDER BY p.name ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, String>(8)?,
                ))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        drop(stmt);

        let mut products = Vec::with_capacity(rows.len());
        for (
            id,
            name,
            odia_name,
            category_id,
            classification,
            hsn_code,
            created_at,
            updated_at,
            category_name,
        ) in rows
        {
            let mut variant_stmt = conn
                .prepare(
                    "SELECT id, pack_size_value, pack_size_type
                     FROM variants WHERE product_id = ?1 ORDER BY id ASC",
                )
                .map_err(db_err)?;
            let variants = variant_stmt
                .query_map(params![id], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })
                .map_err(db_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_err)?;
            drop(variant_stmt);

            let mut variant_values = Vec::with_capacity(variants.len());
            for (variant_id, pack_size_value, pack_size_type) in variants {
                let mut batch_stmt = conn
                    .prepare(
                        "SELECT id, batch_no, mrp, mfg_date, exp_date, COALESCE(units_sold, 0)
                         FROM batches WHERE variant_id = ?1 ORDER BY id DESC",
                    )
                    .map_err(db_err)?;
                let batches = batch_stmt
                    .query_map(params![variant_id], |r| {
                        Ok(serde_json::json!({
                            "id": r.get::<_, i64>(0)?,
                            "variant_id": variant_id,
                            "batch_no": r.get::<_, String>(1)?,
                            "mrp": r.get::<_, f64>(2)?,
                            "mfg_date": r.get::<_, Option<String>>(3)?,
                            "exp_date": r.get::<_, Option<String>>(4)?,
                            "units_sold": r.get::<_, i64>(5)?,
                        }))
                    })
                    .map_err(db_err)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(db_err)?;
                drop(batch_stmt);

                variant_values.push(serde_json::json!({
                    "id": variant_id,
                    "product_id": id,
                    "pack_size_value": pack_size_value,
                    "pack_size_type": pack_size_type,
                    "batches": batches,
                }));
            }

            products.push(serde_json::json!({
                "id": id,
                "name": name,
                "odia_name": odia_name,
                "category_id": category_id,
                "category_name": category_name,
                "classification": classification,
                "hsn_code": hsn_code,
                "created_at": created_at,
                "updated_at": updated_at,
                "variants": variant_values,
            }));
        }
        Ok(products)
    }

    pub fn get_product(&self, id: i64) -> Result<Option<ProductRecord>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, odia_name, category_id, classification,
                        COALESCE(hsn_code, '30049011'), COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM products
                 WHERE id = ?1",
            )
            .map_err(db_err)?;
        stmt.query_row(params![id], map_product_row)
            .optional()
            .map_err(db_err)
    }

    pub fn create_product(&self, input: &ProductInput) -> Result<ProductRecord, DomainError> {
        let conn = self.lock()?;
        let hsn = input.hsn_code.as_deref().unwrap_or("30049011");
        conn.execute(
            "INSERT INTO products (name, odia_name, category_id, classification, hsn_code)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                input.name.trim(),
                input.odia_name.as_deref(),
                input.category_id,
                input.classification.as_deref(),
                hsn,
            ],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        drop(conn);
        self.get_product(id)?
            .ok_or_else(|| DomainError::not_found("Product"))
    }

    pub fn update_product(
        &self,
        id: i64,
        update: &ProductUpdate,
    ) -> Result<Option<ProductRecord>, DomainError> {
        let existing = match self.get_product(id)? {
            Some(p) => p,
            None => return Ok(None),
        };
        let conn = self.lock()?;
        conn.execute(
            "UPDATE products
             SET name = ?1, odia_name = ?2, category_id = ?3,
                 classification = ?4, hsn_code = ?5, updated_at = CURRENT_TIMESTAMP
             WHERE id = ?6",
            params![
                update.name.as_deref().unwrap_or(&existing.name).trim(),
                update
                    .odia_name
                    .as_deref()
                    .or(existing.odia_name.as_deref()),
                update.category_id.unwrap_or(existing.category_id),
                update
                    .classification
                    .as_deref()
                    .or(existing.classification.as_deref()),
                update.hsn_code.as_deref().unwrap_or(&existing.hsn_code),
                id,
            ],
        )
        .map_err(db_err)?;
        drop(conn);
        self.get_product(id)
    }

    pub fn delete_product(&self, id: i64) -> Result<bool, DomainError> {
        let conn = self.lock()?;
        let affected = conn
            .execute("DELETE FROM products WHERE id = ?1", params![id])
            .map_err(db_err)?;
        Ok(affected > 0)
    }

    // ---- Billing (invoices & payments) ----

    pub fn list_invoices(&self) -> Result<Vec<InvoiceRecord>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, customer_id, invoice_no, invoice_date, due_date,
                        COALESCE(total_amount, 0), COALESCE(total_discount, 0),
                        COALESCE(total_gst, 0), COALESCE(round_off, 0),
                        COALESCE(grand_total, 0), COALESCE(previous_due, 0),
                        notes, COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM invoices
                 ORDER BY id DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], map_invoice_row)
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn get_invoice(&self, id: i64) -> Result<Option<InvoiceRecord>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, customer_id, invoice_no, invoice_date, due_date,
                        COALESCE(total_amount, 0), COALESCE(total_discount, 0),
                        COALESCE(total_gst, 0), COALESCE(round_off, 0),
                        COALESCE(grand_total, 0), COALESCE(previous_due, 0),
                        notes, COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM invoices
                 WHERE id = ?1",
            )
            .map_err(db_err)?;
        stmt.query_row(params![id], map_invoice_row)
            .optional()
            .map_err(db_err)
    }

    pub fn create_invoice(&self, input: &InvoiceInput) -> Result<InvoiceRecord, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO invoices (
                customer_id, invoice_no, invoice_date, due_date,
                total_amount, total_discount, total_gst, round_off,
                grand_total, previous_due, notes
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                input.customer_id,
                input.invoice_no.trim(),
                input.invoice_date.as_deref(),
                input.due_date.as_deref(),
                input.total_amount,
                input.total_discount,
                input.total_gst,
                input.round_off,
                input.grand_total,
                input.previous_due,
                input.notes.as_deref(),
            ],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        drop(conn);
        self.recalculate_ledgers()?;
        self.get_invoice(id)?
            .ok_or_else(|| DomainError::not_found("Invoice"))
    }

    pub fn update_invoice(
        &self,
        id: i64,
        input: &InvoiceInput,
    ) -> Result<Option<InvoiceRecord>, DomainError> {
        if self.get_invoice(id)?.is_none() {
            return Ok(None);
        }
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "UPDATE invoices
                 SET customer_id = ?1, invoice_no = ?2, invoice_date = ?3, due_date = ?4,
                     total_amount = ?5, total_discount = ?6, total_gst = ?7, round_off = ?8,
                     grand_total = ?9, previous_due = ?10, notes = ?11, updated_at = CURRENT_TIMESTAMP
                 WHERE id = ?12",
                params![
                    input.customer_id,
                    input.invoice_no.trim(),
                    input.invoice_date.as_deref(),
                    input.due_date.as_deref(),
                    input.total_amount,
                    input.total_discount,
                    input.total_gst,
                    input.round_off,
                    input.grand_total,
                    input.previous_due,
                    input.notes.as_deref(),
                    id,
                ],
            )
            .map_err(db_err)?;
        drop(conn);
        if affected == 0 {
            Ok(None)
        } else {
            self.recalculate_ledgers()?;
            self.get_invoice(id)
        }
    }

    pub fn delete_invoice(&self, id: i64) -> Result<bool, DomainError> {
        let conn = self.lock()?;
        let affected = conn
            .execute("DELETE FROM invoices WHERE id = ?1", params![id])
            .map_err(db_err)?;
        drop(conn);
        if affected > 0 {
            self.recalculate_ledgers()?;
        }
        Ok(affected > 0)
    }

    pub fn list_payments(&self) -> Result<Vec<PaymentRecord>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, customer_id, type, COALESCE(amount, 0), COALESCE(credit_amount, 0),
                        reason, payment_medium, reference_number, payment_date,
                        invoice_id, notes, COALESCE(created_at, '')
                 FROM payments
                 ORDER BY id DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], map_payment_row)
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_payment(&self, input: &PaymentInput) -> Result<PaymentRecord, DomainError> {
        let conn = self.lock()?;
        let payment_type = input.payment_type.as_deref().unwrap_or("PAYMENT");
        conn.execute(
            "INSERT INTO payments (
                customer_id, type, amount, credit_amount, reason,
                payment_medium, reference_number, payment_date, invoice_id, notes
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                input.customer_id,
                payment_type,
                input.amount,
                input.credit_amount,
                input.reason.as_deref(),
                input.payment_medium.as_deref(),
                input.reference_number.as_deref(),
                input.payment_date.as_deref(),
                input.invoice_id,
                input.notes.as_deref(),
            ],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        let mut stmt = conn
            .prepare(
                "SELECT id, customer_id, type, COALESCE(amount, 0), COALESCE(credit_amount, 0),
                        reason, payment_medium, reference_number, payment_date,
                        invoice_id, notes, COALESCE(created_at, '')
                 FROM payments
                 WHERE id = ?1",
            )
            .map_err(db_err)?;
        let payment = stmt.query_row(params![id], map_payment_row).map_err(db_err)?;
        drop(stmt);
        drop(conn);
        self.recalculate_ledgers()?;
        Ok(payment)
    }

    pub fn update_payment(
        &self,
        id: i64,
        input: &PaymentInput,
    ) -> Result<Option<PaymentRecord>, DomainError> {
        let conn = self.lock()?;
        let existing = conn
            .query_row(
                "SELECT customer_id, type, amount, credit_amount, reason, payment_medium,
                        reference_number, payment_date, invoice_id, notes
                 FROM payments WHERE id = ?1",
                params![id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, f64>(2)?,
                        r.get::<_, f64>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, Option<String>>(7)?,
                        r.get::<_, Option<i64>>(8)?,
                        r.get::<_, Option<String>>(9)?,
                    ))
                },
            )
            .optional()
            .map_err(db_err)?;
        let Some((_customer_id, existing_type, existing_amount, existing_credit, existing_reason,
            existing_medium, existing_reference, existing_date, existing_invoice, existing_notes)) = existing else {
            return Ok(None);
        };
        let affected = conn
            .execute(
                "UPDATE payments
                 SET customer_id = ?1, type = ?2, amount = ?3, credit_amount = ?4,
                     reason = ?5, payment_medium = ?6, reference_number = ?7,
                     payment_date = ?8, invoice_id = ?9, notes = ?10
                 WHERE id = ?11",
                params![
                    input.customer_id,
                    input.payment_type.as_deref().unwrap_or(existing_type.as_str()),
                    if input.amount > 0.0 { input.amount } else { existing_amount },
                    if input.credit_amount > 0.0 { input.credit_amount } else { existing_credit },
                    input.reason.as_deref().or(existing_reason.as_deref()),
                    input.payment_medium.as_deref().or(existing_medium.as_deref()),
                    input.reference_number.as_deref().or(existing_reference.as_deref()),
                    input.payment_date.as_deref().or(existing_date.as_deref()),
                    input.invoice_id.or(existing_invoice),
                    input.notes.as_deref().or(existing_notes.as_deref()),
                    id,
                ],
            )
            .map_err(db_err)?;
        drop(conn);
        if affected == 0 {
            Ok(None)
        } else {
            self.recalculate_ledgers()?;
            self.list_payments()?.into_iter().find(|p| p.id == id).ok_or_else(|| DomainError::not_found("Payment")).map(Some)
        }
    }

    pub fn delete_payment(&self, id: i64) -> Result<bool, DomainError> {
        let conn = self.lock()?;
        let affected = conn
            .execute("DELETE FROM payments WHERE id = ?1", params![id])
            .map_err(db_err)?;
        drop(conn);
        if affected > 0 {
            self.recalculate_ledgers()?;
        }
        Ok(affected > 0)
    }

    pub fn recalculate_ledgers(&self) -> Result<usize, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, COALESCE(opening_balance, 0)
                 FROM contacts
                 ORDER BY id ASC",
            )
            .map_err(db_err)?;
        let contacts = stmt
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, f64>(1)?)))
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        drop(stmt);

        let mut updated = 0usize;
        for (customer_id, opening_balance) in contacts {
            let total_bills: f64 = conn
                .query_row(
                    "SELECT COALESCE(SUM(grand_total), 0)
                     FROM invoices WHERE customer_id = ?1",
                    params![customer_id],
                    |row| row.get(0),
                )
                .map_err(db_err)?;
            let (total_payments, total_credits): (f64, f64) = conn
                .query_row(
                    "SELECT
                        COALESCE(SUM(CASE WHEN type = 'PAYMENT' THEN amount ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN type = 'CREDIT_NOTE' THEN COALESCE(credit_amount, amount, 0) ELSE 0 END), 0)
                     FROM payments WHERE customer_id = ?1",
                    params![customer_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(db_err)?;
            let bill_count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM invoices WHERE customer_id = ?1",
                    params![customer_id],
                    |row| row.get(0),
                )
                .map_err(db_err)?;
            let payment_count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM payments WHERE customer_id = ?1",
                    params![customer_id],
                    |row| row.get(0),
                )
                .map_err(db_err)?;
            let current_due = opening_balance + total_bills - total_payments - total_credits;
            let status = if current_due > 0.01 {
                "OUTSTANDING"
            } else if current_due < -0.01 {
                "CREDIT_BALANCE"
            } else {
                "SETTLED"
            };
            let existing_ledger = conn
                .query_row(
                    "SELECT id FROM ledger WHERE customer_id = ?1",
                    params![customer_id],
                    |row| row.get::<_, i64>(0),
                )
                .optional()
                .map_err(db_err)?;
            if existing_ledger.is_some() {
                conn.execute(
                    "UPDATE ledger
                     SET current_due = ?1, total_debit = ?2, total_credit = ?3,
                         current_status = ?4, total_bills = ?5, total_payments = ?6,
                         updated_at = CURRENT_TIMESTAMP
                     WHERE customer_id = ?7",
                    params![
                        current_due,
                        opening_balance + total_bills,
                        total_payments + total_credits,
                        status,
                        bill_count,
                        payment_count,
                        customer_id,
                    ],
                )
                .map_err(db_err)?;
            } else {
                conn.execute(
                    "INSERT INTO ledger (
                        customer_id, current_due, total_debit, total_credit, current_status,
                        total_bills, total_payments, created_at, updated_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)",
                    params![
                        customer_id,
                        current_due,
                        opening_balance + total_bills,
                        total_payments + total_credits,
                        status,
                        bill_count,
                        payment_count,
                    ],
                )
                .map_err(db_err)?;
            }
            let mut invoice_stmt = conn
                .prepare(
                    "SELECT id, COALESCE(invoice_date, created_at, ''), COALESCE(created_at, ''),
                            COALESCE(grand_total, 0)
                     FROM invoices
                     WHERE customer_id = ?1
                     ORDER BY COALESCE(invoice_date, created_at) ASC, id ASC",
                )
                .map_err(db_err)?;
            let invoices = invoice_stmt
                .query_map(params![customer_id], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, f64>(3)?,
                    ))
                })
                .map_err(db_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_err)?;
            drop(invoice_stmt);

            let mut payment_stmt = conn
                .prepare(
                    "SELECT id, type, COALESCE(amount, 0), COALESCE(credit_amount, 0),
                            COALESCE(payment_date, created_at, ''), COALESCE(created_at, '')
                     FROM payments
                     WHERE customer_id = ?1",
                )
                .map_err(db_err)?;
            let payments = payment_stmt
                .query_map(params![customer_id], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, f64>(2)?,
                        row.get::<_, f64>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                    ))
                })
                .map_err(db_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_err)?;
            drop(payment_stmt);

            for (invoice_id, invoice_date, invoice_created, _) in &invoices {
                let prior_invoices: f64 = invoices
                    .iter()
                    .filter(|(id, date, created, _)| {
                        is_strictly_prior(
                            date,
                            created,
                            *id,
                            invoice_date,
                            invoice_created,
                            Some(*invoice_id),
                        )
                    })
                    .map(|(_, _, _, total)| *total)
                    .sum();
                let prior_credits: f64 = payments
                    .iter()
                    .filter(|(id, _, _, _, date, created)| {
                        is_strictly_prior(
                            date,
                            created,
                            *id,
                            invoice_date,
                            invoice_created,
                            None,
                        )
                    })
                    .map(|(_, kind, amount, credit_amount, _, _)| {
                        if kind.eq_ignore_ascii_case("CREDIT_NOTE") {
                            if *credit_amount > 0.0 { *credit_amount } else { *amount }
                        } else {
                            *amount
                        }
                    })
                    .sum();
                let previous_due = opening_balance + prior_invoices - prior_credits;
                conn.execute(
                    "UPDATE invoices SET previous_due = ?1 WHERE id = ?2",
                    params![previous_due, invoice_id],
                )
                .map_err(db_err)?;
            }
            updated += 1;
        }
        Ok(updated)
    }

    // ---- Analytics (read-only cross-domain KPIs) ----

    pub fn get_analytics_summary(&self) -> Result<AnalyticsSummary, DomainError> {
        let conn = self.lock()?;
        let total_contacts: i64 = conn
            .query_row("SELECT COUNT(*) FROM contacts", [], |r| r.get(0))
            .map_err(db_err)?;
        let total_products: i64 = conn
            .query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))
            .map_err(db_err)?;
        let (total_invoices, gross_sales): (i64, f64) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(grand_total), 0) FROM invoices",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        let (total_payments, total_collected): (i64, f64) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(amount), 0) FROM payments WHERE type = 'PAYMENT'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        let total_credit_notes: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(credit_amount), 0) FROM payments WHERE type = 'CREDIT_NOTE'",
                [],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let total_opening_balance: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(opening_balance), 0) FROM contacts",
                [],
                |r| r.get(0),
            )
            .map_err(db_err)?;

        let total_outstanding_due =
            total_opening_balance + gross_sales - total_collected - total_credit_notes;

        Ok(AnalyticsSummary {
            total_contacts,
            total_products,
            total_invoices,
            total_payments,
            gross_sales,
            total_collected,
            total_credit_notes,
            total_opening_balance,
            total_outstanding_due,
        })
    }

    // ---- Manufacturing (raw materials) ----

    pub fn list_raw_materials(&self) -> Result<Vec<RawMaterialRecord>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, odia_name, COALESCE(type, 'Botanical Herb'),
                        COALESCE(uom, 'KG'), COALESCE(current_stock, 0),
                        COALESCE(reorder_level, 10), COALESCE(storage_location, 'Godown Rack A-1'),
                        COALESCE(hsn_code, '1211'), COALESCE(shelf_life_months, 24),
                        COALESCE(is_active, 1), notes, COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM raw_materials
                 ORDER BY name ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], map_raw_material_row)
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_raw_material(
        &self,
        input: &RawMaterialInput,
    ) -> Result<RawMaterialRecord, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO raw_materials (
                name, odia_name, type, uom, current_stock, reorder_level,
                storage_location, hsn_code, shelf_life_months, notes
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                input.name.trim(),
                input.odia_name.as_deref(),
                input.material_type.as_deref().unwrap_or("Botanical Herb"),
                input.uom.as_deref().unwrap_or("KG"),
                input.current_stock,
                input.reorder_level.unwrap_or(10.0),
                input
                    .storage_location
                    .as_deref()
                    .unwrap_or("Godown Rack A-1"),
                input.hsn_code.as_deref().unwrap_or("1211"),
                input.shelf_life_months.unwrap_or(24),
                input.notes.as_deref(),
            ],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        let mut stmt = conn
            .prepare(
                "SELECT id, name, odia_name, COALESCE(type, 'Botanical Herb'),
                        COALESCE(uom, 'KG'), COALESCE(current_stock, 0),
                        COALESCE(reorder_level, 10), COALESCE(storage_location, 'Godown Rack A-1'),
                        COALESCE(hsn_code, '1211'), COALESCE(shelf_life_months, 24),
                        COALESCE(is_active, 1), notes, COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM raw_materials
                 WHERE id = ?1",
            )
            .map_err(db_err)?;
        stmt.query_row(params![id], map_raw_material_row)
            .map_err(db_err)
    }

    // ---- Directory (company_staff) ----

    pub fn list_staff(&self) -> Result<Vec<StaffRecord>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, emp_code, full_name, COALESCE(department, 'General'),
                        COALESCE(designation, 'Staff'), COALESCE(role_type, 'Worker'),
                        phone, email, COALESCE(status, 'ACTIVE'),
                        COALESCE(is_authorized_signatory, 0),
                        COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM company_staff
                 ORDER BY full_name ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], map_staff_row)
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_staff(&self, input: &StaffMemberInput) -> Result<StaffRecord, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO company_staff (
                emp_code, full_name, department, designation, role_type,
                phone, email, is_authorized_signatory
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                input.emp_code.trim(),
                input.full_name.trim(),
                input.department.as_deref().unwrap_or("General"),
                input.designation.as_deref().unwrap_or("Staff"),
                input.role_type.as_deref().unwrap_or("Worker"),
                input.phone.as_deref(),
                input.email.as_deref(),
                i32::from(input.is_authorized_signatory),
            ],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        let mut stmt = conn
            .prepare(
                "SELECT id, emp_code, full_name, COALESCE(department, 'General'),
                        COALESCE(designation, 'Staff'), COALESCE(role_type, 'Worker'),
                        phone, email, COALESCE(status, 'ACTIVE'),
                        COALESCE(is_authorized_signatory, 0),
                        COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM company_staff
                 WHERE id = ?1",
            )
            .map_err(db_err)?;
        stmt.query_row(params![id], map_staff_row).map_err(db_err)
    }

    // ---- Business Settings (deduplicated app_settings; zero shell/Docker keys) ----

    pub fn list_settings(&self) -> Result<Vec<SettingRecord>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT setting_key, setting_value, COALESCE(setting_type, 'string'),
                        COALESCE(updated_at, '')
                 FROM app_settings
                 ORDER BY setting_key ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], map_setting_row)
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn upsert_setting(&self, input: &SettingInput) -> Result<SettingRecord, DomainError> {
        let conn = self.lock()?;
        let key = input.setting_key.trim();
        let stype = input.setting_type.as_deref().unwrap_or("string");
        conn.execute(
            "INSERT INTO app_settings (id, setting_key, setting_value, setting_type)
             VALUES (?1, ?1, ?2, ?3)
             ON CONFLICT(setting_key) DO UPDATE SET
               setting_value = excluded.setting_value,
               setting_type = excluded.setting_type,
               updated_at = CURRENT_TIMESTAMP",
            params![key, input.setting_value, stype],
        )
        .map_err(db_err)?;
        let mut stmt = conn
            .prepare(
                "SELECT setting_key, setting_value, COALESCE(setting_type, 'string'),
                        COALESCE(updated_at, '')
                 FROM app_settings
                 WHERE setting_key = ?1",
            )
            .map_err(db_err)?;
        stmt.query_row(params![key], map_setting_row)
            .map_err(db_err)
    }

    // ---- Auth Users ----

    pub fn create_user(
        &self,
        username: &str,
        password_hash: &str,
        full_name: Option<&str>,
        email: Option<&str>,
        role: &str,
    ) -> Result<String, DomainError> {
        let conn = self.lock()?;
        let id = format!("usr_{}", username.to_ascii_lowercase());
        conn.execute(
            "INSERT INTO users (id, username, password_hash, full_name, email, role)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, username, password_hash, full_name, email, role],
        )
        .map_err(db_err)?;
        Ok(id)
    }

    pub fn find_user_for_login(
        &self,
        username: &str,
    ) -> Result<Option<(String, String, String)>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, COALESCE(role, 'worker'), COALESCE(password_hash, '')
                 FROM users
                 WHERE username = ?1",
            )
            .map_err(db_err)?;
        stmt.query_row(params![username], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()
            .map_err(db_err)
    }

    // ---- Variants & Batches ----

    pub fn list_variants(&self, product_id: i64) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, product_id, pack_size_value, pack_size_type
                 FROM variants WHERE product_id = ?1 ORDER BY id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![product_id], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "product_id": r.get::<_, i64>(1)?,
                    "pack_size_value": r.get::<_, String>(2)?,
                    "pack_size_type": r.get::<_, String>(3)?,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_variant(
        &self,
        product_id: i64,
        pack_size_value: &str,
        pack_size_type: &str,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO variants (product_id, pack_size_value, pack_size_type) VALUES (?1, ?2, ?3)",
            params![product_id, pack_size_value.trim(), pack_size_type.trim()],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "product_id": product_id,
            "pack_size_value": pack_size_value.trim(),
            "pack_size_type": pack_size_type.trim(),
        }))
    }

    pub fn update_variant(
        &self,
        id: i64,
        pack_size_value: Option<&str>,
        pack_size_type: Option<&str>,
    ) -> Result<Option<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let existing = conn
            .query_row(
                "SELECT product_id, pack_size_value, pack_size_type
                 FROM variants WHERE id = ?1",
                params![id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(db_err)?;
        let Some((product_id, existing_value, existing_type)) = existing else {
            return Ok(None);
        };
        let next_value = pack_size_value
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(existing_value.as_str());
        let next_type = pack_size_type
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(existing_type.as_str());
        if next_value.is_empty() || next_type.is_empty() {
            return Err(DomainError::validation(
                "pack_size_value and pack_size_type must not be blank",
            ));
        }
        let affected = conn
            .execute(
                "UPDATE variants
                 SET pack_size_value = ?1, pack_size_type = ?2, updated_at = CURRENT_TIMESTAMP
                 WHERE id = ?3",
                params![next_value, next_type, id],
            )
            .map_err(db_err)?;
        if affected == 0 {
            return Ok(None);
        }
        Ok(Some(serde_json::json!({
            "id": id,
            "product_id": product_id,
            "pack_size_value": next_value,
            "pack_size_type": next_type,
        })))
    }

    pub fn delete_variant(&self, id: i64) -> Result<bool, DomainError> {
        let conn = self.lock()?;
        let affected = conn
            .execute("DELETE FROM variants WHERE id = ?1", params![id])
            .map_err(db_err)?;
        Ok(affected > 0)
    }

    pub fn list_batches(&self, variant_id: i64) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, variant_id, batch_no, mrp, mfg_date, exp_date, COALESCE(units_sold, 0)
                 FROM batches WHERE variant_id = ?1 ORDER BY id DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![variant_id], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "variant_id": r.get::<_, i64>(1)?,
                    "batch_no": r.get::<_, String>(2)?,
                    "mrp": r.get::<_, f64>(3)?,
                    "mfg_date": r.get::<_, Option<String>>(4)?,
                    "exp_date": r.get::<_, Option<String>>(5)?,
                    "units_sold": r.get::<_, i64>(6)?,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_batch(
        &self,
        variant_id: i64,
        batch_no: &str,
        mrp: f64,
        mfg_date: Option<&str>,
        exp_date: Option<&str>,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO batches (variant_id, batch_no, mrp, mfg_date, exp_date)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![variant_id, batch_no.trim(), mrp, mfg_date, exp_date],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "variant_id": variant_id,
            "batch_no": batch_no.trim(),
            "mrp": mrp,
            "mfg_date": mfg_date,
            "exp_date": exp_date,
            "units_sold": 0,
        }))
    }

    pub fn update_batch(
        &self,
        id: i64,
        batch_no: Option<&str>,
        mrp: Option<f64>,
        mfg_date: Option<Option<&str>>,
        exp_date: Option<Option<&str>>,
        units_sold: Option<i64>,
    ) -> Result<Option<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let existing = conn
            .query_row(
                "SELECT variant_id, batch_no, mrp, mfg_date, exp_date, COALESCE(units_sold, 0)
                 FROM batches WHERE id = ?1",
                params![id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, f64>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, i64>(5)?,
                    ))
                },
            )
            .optional()
            .map_err(db_err)?;
        let Some((
            variant_id,
            existing_batch_no,
            existing_mrp,
            existing_mfg,
            existing_exp,
            existing_units,
        )) = existing
        else {
            return Ok(None);
        };

        let next_batch_no = batch_no
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(existing_batch_no.as_str());
        let next_mrp = mrp.unwrap_or(existing_mrp);
        let next_mfg = match mfg_date {
            Some(value) => value,
            None => existing_mfg.as_deref(),
        };
        let next_exp = match exp_date {
            Some(value) => value,
            None => existing_exp.as_deref(),
        };
        let next_units = units_sold.unwrap_or(existing_units);
        if next_mrp < 0.0 {
            return Err(DomainError::validation("mrp must be non-negative"));
        }

        let affected = conn
            .execute(
                "UPDATE batches
                 SET batch_no = ?1, mrp = ?2, mfg_date = ?3, exp_date = ?4,
                     units_sold = ?5, updated_at = CURRENT_TIMESTAMP
                 WHERE id = ?6",
                params![next_batch_no, next_mrp, next_mfg, next_exp, next_units, id],
            )
            .map_err(db_err)?;
        if affected == 0 {
            return Ok(None);
        }
        Ok(Some(serde_json::json!({
            "id": id,
            "variant_id": variant_id,
            "batch_no": next_batch_no,
            "mrp": next_mrp,
            "mfg_date": next_mfg,
            "exp_date": next_exp,
            "units_sold": next_units,
        })))
    }

    pub fn delete_batch(&self, id: i64) -> Result<bool, DomainError> {
        let conn = self.lock()?;
        let affected = conn
            .execute("DELETE FROM batches WHERE id = ?1", params![id])
            .map_err(db_err)?;
        Ok(affected > 0)
    }

    // ---- Invoice Items, Orders, Estimates ----

    pub fn list_invoice_items(
        &self,
        invoice_id: i64,
    ) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT ii.id, ii.invoice_id, ii.product_id, p.name, ii.variant_id, ii.batch_id,
                        ii.qty, ii.rate, COALESCE(ii.gst_percent, 0), COALESCE(ii.final_amount, 0)
                 FROM invoice_items ii
                 LEFT JOIN products p ON p.id = ii.product_id
                 WHERE ii.invoice_id = ?1
                 ORDER BY ii.id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![invoice_id], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "invoice_id": r.get::<_, i64>(1)?,
                    "product_id": r.get::<_, Option<i64>>(2)?,
                    "product_name": r.get::<_, Option<String>>(3)?,
                    "variant_id": r.get::<_, Option<i64>>(4)?,
                    "batch_id": r.get::<_, Option<i64>>(5)?,
                    "qty": r.get::<_, i64>(6)?,
                    "rate": r.get::<_, f64>(7)?,
                    "gst_percent": r.get::<_, f64>(8)?,
                    "final_amount": r.get::<_, f64>(9)?,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn list_all_invoice_items_map(
        &self,
    ) -> Result<std::collections::HashMap<i64, Vec<serde_json::Value>>, DomainError> {
        let conn = self.lock()?;
        let mut map: std::collections::HashMap<i64, Vec<serde_json::Value>> =
            std::collections::HashMap::new();
        let mut stmt = conn
            .prepare(
                "SELECT ii.id, ii.invoice_id, ii.product_id, p.name, ii.variant_id, ii.batch_id,
                        ii.qty, ii.rate, COALESCE(ii.gst_percent, 0), COALESCE(ii.final_amount, 0)
                 FROM invoice_items ii
                 LEFT JOIN products p ON p.id = ii.product_id
                 ORDER BY ii.id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                let invoice_id: i64 = r.get(1)?;
                Ok((
                    invoice_id,
                    serde_json::json!({
                        "id": r.get::<_, i64>(0)?,
                        "invoice_id": invoice_id,
                        "product_id": r.get::<_, Option<i64>>(2)?,
                        "product_name": r.get::<_, Option<String>>(3)?,
                        "variant_id": r.get::<_, Option<i64>>(4)?,
                        "batch_id": r.get::<_, Option<i64>>(5)?,
                        "qty": r.get::<_, i64>(6)?,
                        "rate": r.get::<_, f64>(7)?,
                        "gst_percent": r.get::<_, f64>(8)?,
                        "final_amount": r.get::<_, f64>(9)?,
                    }),
                ))
            })
            .map_err(db_err)?;
        for row in rows.flatten() {
            map.entry(row.0).or_default().push(row.1);
        }
        Ok(map)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_invoice_item(
        &self,
        invoice_id: i64,
        product_id: Option<i64>,
        variant_id: Option<i64>,
        batch_id: Option<i64>,
        qty: i64,
        rate: f64,
        gst_percent: f64,
        final_amount: f64,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO invoice_items (invoice_id, product_id, variant_id, batch_id, qty, rate, gst_percent, final_amount)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![invoice_id, product_id, variant_id, batch_id, qty, rate, gst_percent, final_amount],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "invoice_id": invoice_id,
            "product_id": product_id,
            "variant_id": variant_id,
            "batch_id": batch_id,
            "qty": qty,
            "rate": rate,
            "gst_percent": gst_percent,
            "final_amount": final_amount,
        }))
    }

    pub fn list_orders(&self) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let cols: std::collections::HashSet<String> = {
            let mut stmt = conn.prepare("PRAGMA table_info(orders)").map_err(db_err)?;
            let names = stmt
                .query_map([], |r| r.get::<_, String>(1))
                .map_err(db_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_err)?;
            names.into_iter().collect()
        };

        let col_or_null = |name: &str| {
            if cols.contains(name) {
                name.to_string()
            } else {
                "NULL".to_string()
            }
        };

        let sql = format!(
            "SELECT o.id, o.customer_id, o.order_number, COALESCE(o.status, 'PENDING'), COALESCE(o.total_amount, 0), o.order_notes,
                    {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, c.name
             FROM orders o
             LEFT JOIN contacts c ON c.id = o.customer_id
             ORDER BY o.id DESC",
            col_or_null("created_at").replace("created_at", "o.created_at"),
            col_or_null("order_date").replace("order_date", "o.order_date"),
            col_or_null("current_stage").replace("current_stage", "o.current_stage"),
            col_or_null("delivery_date").replace("delivery_date", "o.delivery_date"),
            col_or_null("bill_reference").replace("bill_reference", "o.bill_reference"),
            col_or_null("qc_date").replace("qc_date", "o.qc_date"),
            col_or_null("delivery_notes").replace("delivery_notes", "o.delivery_notes"),
            col_or_null("transport").replace("transport", "o.transport"),
            col_or_null("lr_no").replace("lr_no", "o.lr_no"),
            col_or_null("lr_date").replace("lr_date", "o.lr_date"),
            col_or_null("cases").replace("cases", "o.cases"),
        );

        let mut stmt = conn.prepare(&sql).map_err(db_err)?;
        let mut rows = stmt
            .query_map([], |r| {
                let id: i64 = r.get(0)?;
                let created_at: Option<String> = r.get(6)?;
                let order_date: Option<String> = r.get(7)?;
                let current_stage: Option<String> = r.get(8)?;
                let delivery_date: Option<String> = r.get(9)?;
                let bill_reference: Option<String> = r.get(10)?;
                let qc_date: Option<String> = r.get(11)?;
                let delivery_notes: Option<String> = r.get(12)?;
                let transport: Option<String> = r.get(13)?;
                let lr_no: Option<String> = r.get(14)?;
                let lr_date: Option<String> = r.get(15)?;
                let cases: Option<i64> = r.get(16)?;
                let customer_name: Option<String> = r.get(17)?;
                let order_date_val = order_date.or_else(|| created_at.clone());
                Ok(serde_json::json!({
                    "id": id,
                    "customer_id": r.get::<_, i64>(1)?,
                    "customer_name": customer_name.unwrap_or_else(|| "Unknown".to_string()),
                    "order_number": r.get::<_, String>(2)?,
                    "status": r.get::<_, String>(3)?,
                    "total_amount": r.get::<_, f64>(4)?,
                    "order_notes": r.get::<_, Option<String>>(5)?,
                    "created_at": created_at,
                    "order_date": order_date_val,
                    "current_stage": current_stage,
                    "qc_date": qc_date,
                    "delivery_date": delivery_date,
                    "delivery_notes": delivery_notes,
                    "transport": transport,
                    "lr_no": lr_no,
                    "lr_date": lr_date,
                    "cases": cases,
                    "bill_reference": bill_reference,
                    "items": [],
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;

        let has_order_items: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='order_items'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        if has_order_items > 0 {
            let mut items_by_order: std::collections::HashMap<i64, Vec<serde_json::Value>> =
                std::collections::HashMap::new();
            if let Ok(mut istmt) = conn.prepare(
                "SELECT oi.order_id, oi.quantity, COALESCE(oi.received_quantity, 0), COALESCE(oi.unit_price, 0),
                        COALESCE(p.name, ''), COALESCE(v.pack_size_value, ''), COALESCE(v.pack_size_type, '')
                 FROM order_items oi
                 LEFT JOIN products p ON p.id = oi.product_id
                 LEFT JOIN variants v ON v.id = oi.variant_id
                 ORDER BY oi.id ASC",
            ) {
                if let Ok(iter) = istmt.query_map([], |r| {
                    let pname: String = r.get(4)?;
                    let pval: String = r.get(5)?;
                    let ptype: String = r.get(6)?;
                    let pack = format!("{pval} {ptype}").trim().to_string();
                    let qty: i64 = r.get(1)?;
                    let unit_price: f64 = r.get(3)?;
                    Ok((
                        r.get::<_, i64>(0)?,
                        serde_json::json!({
                            "product_name": if pname.trim().is_empty() { "Item".to_string() } else { pname },
                            "pack": pack,
                            "quantity": qty,
                            "received_quantity": r.get::<_, i64>(2)?,
                            "unit_price": unit_price,
                            "line_total": qty as f64 * unit_price,
                        }),
                    ))
                }) {
                    for pair in iter.flatten() {
                        items_by_order.entry(pair.0).or_default().push(pair.1);
                    }
                }
            }
            for order in &mut rows {
                if let Some(id) = order.get("id").and_then(|v| v.as_i64()) {
                    if let Some(items) = items_by_order.remove(&id) {
                        order["items"] = serde_json::Value::Array(items);
                    }
                }
            }
        }

        Ok(rows)
    }

    pub fn create_order(
        &self,
        customer_id: i64,
        order_number: &str,
        status: &str,
        total_amount: f64,
        order_notes: Option<&str>,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO orders (customer_id, order_number, status, total_amount, order_notes)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                customer_id,
                order_number.trim(),
                status,
                total_amount,
                order_notes
            ],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "customer_id": customer_id,
            "order_number": order_number.trim(),
            "status": status,
            "total_amount": total_amount,
            "order_notes": order_notes,
        }))
    }

    pub fn list_estimates(&self) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let cols: std::collections::HashSet<String> = {
            let mut stmt = conn.prepare("PRAGMA table_info(estimates)").map_err(db_err)?;
            let names = stmt
                .query_map([], |r| r.get::<_, String>(1))
                .map_err(db_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(db_err)?;
            names.into_iter().collect()
        };

        let col = |name: &str| {
            if cols.contains(name) {
                format!("e.{name}")
            } else {
                "NULL".to_string()
            }
        };

        let sql = format!(
            "SELECT e.id, e.customer_id, e.estimate_no, COALESCE(e.grand_total, 0),
                    {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, c.name
             FROM estimates e
             LEFT JOIN contacts c ON c.id = e.customer_id
             ORDER BY e.id DESC",
            col("notes"),
            col("party_name"),
            col("estimate_date"),
            col("valid_until"),
            col("subject"),
            col("products_json"),
            col("terms_json"),
            col("total_amount"),
            col("total_discount"),
            col("total_sgst"),
            col("total_cgst"),
            col("round_off"),
            col("created_at"),
        );

        let mut stmt = conn.prepare(&sql).map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                let notes: Option<String> = r.get(4)?;
                let party_name: Option<String> = r.get(5)?;
                let estimate_date: Option<String> = r.get(6)?;
                let valid_until: Option<String> = r.get(7)?;
                let subject: Option<String> = r.get(8)?;
                let products_json: Option<String> = r.get(9)?;
                let terms_json: Option<String> = r.get(10)?;
                let total_amount: Option<f64> = r.get(11)?;
                let total_discount: Option<f64> = r.get(12)?;
                let total_sgst: Option<f64> = r.get(13)?;
                let total_cgst: Option<f64> = r.get(14)?;
                let round_off: Option<f64> = r.get(15)?;
                let created_at: Option<String> = r.get(16)?;
                let contact_name: Option<String> = r.get(17)?;
                let resolved_party = party_name.or(contact_name);
                let products = products_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
                    .unwrap_or_else(|| serde_json::json!([]));
                let terms = terms_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
                    .unwrap_or_else(|| serde_json::json!([]));
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "customer_id": r.get::<_, Option<i64>>(1)?,
                    "estimate_no": r.get::<_, String>(2)?,
                    "grand_total": r.get::<_, f64>(3)?,
                    "notes": notes,
                    "party_name": resolved_party,
                    "customer_name": resolved_party,
                    "estimate_date": estimate_date,
                    "valid_until": valid_until,
                    "subject": subject,
                    "products": products,
                    "terms": terms,
                    "total_amount": total_amount.unwrap_or(0.0),
                    "total_discount": total_discount.unwrap_or(0.0),
                    "total_sgst": total_sgst.unwrap_or(0.0),
                    "total_cgst": total_cgst.unwrap_or(0.0),
                    "round_off": round_off.unwrap_or(0.0),
                    "created_at": created_at,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_estimate(
        &self,
        customer_id: i64,
        estimate_no: &str,
        grand_total: f64,
        notes: Option<&str>,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO estimates (customer_id, estimate_no, grand_total, notes)
             VALUES (?1, ?2, ?3, ?4)",
            params![customer_id, estimate_no.trim(), grand_total, notes],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "customer_id": customer_id,
            "estimate_no": estimate_no.trim(),
            "grand_total": grand_total,
            "notes": notes,
        }))
    }

    // ---- Manufacturing BMR, Compliance Licenses & Deadlines ----

    pub fn list_bmr(&self) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, batch_no, product_id, product_name, COALESCE(target_qty, 0), COALESCE(status, 'PLANNED')
                 FROM manufacturing_bmr ORDER BY id DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "batch_no": r.get::<_, String>(1)?,
                    "product_id": r.get::<_, Option<i64>>(2)?,
                    "product_name": r.get::<_, String>(3)?,
                    "target_qty": r.get::<_, f64>(4)?,
                    "status": r.get::<_, String>(5)?,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_bmr(
        &self,
        batch_no: &str,
        product_id: Option<i64>,
        product_name: &str,
        target_qty: f64,
        status: &str,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO manufacturing_bmr (batch_no, product_id, product_name, target_qty, status)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                batch_no.trim(),
                product_id,
                product_name.trim(),
                target_qty,
                status
            ],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "batch_no": batch_no.trim(),
            "product_id": product_id,
            "product_name": product_name.trim(),
            "target_qty": target_qty,
            "status": status,
        }))
    }

    pub fn list_licenses(&self) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, license_name, license_no, authority, expiry_date, COALESCE(status, 'ACTIVE')
                 FROM company_compliances ORDER BY id DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "license_name": r.get::<_, String>(1)?,
                    "license_no": r.get::<_, String>(2)?,
                    "authority": r.get::<_, Option<String>>(3)?,
                    "expiry_date": r.get::<_, Option<String>>(4)?,
                    "status": r.get::<_, String>(5)?,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_license(
        &self,
        license_name: &str,
        license_no: &str,
        authority: Option<&str>,
        expiry_date: Option<&str>,
        status: &str,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO company_compliances (license_name, license_no, authority, expiry_date, status)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![license_name.trim(), license_no.trim(), authority, expiry_date, status],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "license_name": license_name.trim(),
            "license_no": license_no.trim(),
            "authority": authority,
            "expiry_date": expiry_date,
            "status": status,
        }))
    }

    pub fn list_deadlines(&self) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, due_date, COALESCE(status, 'PENDING'), notes
                 FROM compliance_deadlines ORDER BY due_date ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "title": r.get::<_, String>(1)?,
                    "due_date": r.get::<_, String>(2)?,
                    "status": r.get::<_, String>(3)?,
                    "notes": r.get::<_, Option<String>>(4)?,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_deadline(
        &self,
        title: &str,
        due_date: &str,
        status: &str,
        notes: Option<&str>,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO compliance_deadlines (title, due_date, status, notes)
             VALUES (?1, ?2, ?3, ?4)",
            params![title.trim(), due_date.trim(), status, notes],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "title": title.trim(),
            "due_date": due_date.trim(),
            "status": status,
            "notes": notes,
        }))
    }

    // ---- Advanced ERP+CRM Flows ----

    pub fn convert_estimate_to_order(
        &self,
        estimate_id: i64,
    ) -> Result<Option<serde_json::Value>, DomainError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(db_err)?;
        let row: Option<(i64, String, f64, Option<String>)> = tx
            .query_row(
                "SELECT customer_id, estimate_no, COALESCE(grand_total, 0), notes
                 FROM estimates WHERE id = ?1",
                params![estimate_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(db_err)?;
        let Some((customer_id, est_no, grand_total, notes)) = row else {
            return Ok(None);
        };
        let order_number = format!("ORD-FROM-{est_no}");
        tx.execute(
            "INSERT INTO orders (customer_id, order_number, status, total_amount, order_notes)
             VALUES (?1, ?2, 'CONFIRMED', ?3, ?4)",
            params![customer_id, order_number, grand_total, notes],
        )
        .map_err(db_err)?;
        let order_id = tx.last_insert_rowid();
        tx.commit().map_err(db_err)?;
        Ok(Some(serde_json::json!({
            "id": order_id,
            "customer_id": customer_id,
            "order_number": order_number,
            "status": "CONFIRMED",
            "total_amount": grand_total,
            "source_estimate_id": estimate_id
        })))
    }

    pub fn convert_order_to_invoice(
        &self,
        order_id: i64,
    ) -> Result<Option<serde_json::Value>, DomainError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(db_err)?;
        let row: Option<(i64, String, f64, Option<String>)> = tx
            .query_row(
                "SELECT customer_id, order_number, COALESCE(total_amount, 0), order_notes
                 FROM orders WHERE id = ?1",
                params![order_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(db_err)?;
        let Some((customer_id, order_number, total_amount, order_notes)) = row else {
            return Ok(None);
        };
        let invoice_no = format!("INV-FROM-{order_number}");
        tx.execute(
            "INSERT INTO invoices (customer_id, invoice_no, total_amount, grand_total, notes)
             VALUES (?1, ?2, ?3, ?3, ?4)",
            params![customer_id, invoice_no, total_amount, order_notes],
        )
        .map_err(db_err)?;
        let invoice_id = tx.last_insert_rowid();
        tx.execute(
            "UPDATE orders SET status = 'INVOICED' WHERE id = ?1",
            params![order_id],
        )
        .map_err(db_err)?;
        tx.commit().map_err(db_err)?;
        Ok(Some(serde_json::json!({
            "id": invoice_id,
            "customer_id": customer_id,
            "invoice_no": invoice_no,
            "grand_total": total_amount,
            "source_order_id": order_id
        })))
    }

    pub fn get_aging_report(&self) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        let total_invoices: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(grand_total), 0) FROM invoices",
                [],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let total_paid: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(amount), 0) FROM payments WHERE type = 'PAYMENT'",
                [],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let total_credits: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(credit_amount), 0) FROM payments WHERE type = 'CREDIT_NOTE'",
                [],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let net_receivable = (total_invoices - total_paid - total_credits).max(0.0);
        Ok(serde_json::json!({
            "total_invoiced": total_invoices,
            "total_collected": total_paid,
            "total_credit_notes": total_credits,
            "net_receivable": net_receivable,
            "buckets": {
                "current_0_30": net_receivable,
                "days_31_60": 0.0,
                "days_61_90": 0.0,
                "over_90": 0.0
            }
        }))
    }

    pub fn search_products(&self, query: &str) -> Result<Vec<ProductRecord>, DomainError> {
        let conn = self.lock()?;
        let pattern = format!("%{}%", query.trim());
        let mut stmt = conn
            .prepare(
                "SELECT id, name, odia_name, category_id, classification,
                        COALESCE(hsn_code, '30049011'), COALESCE(created_at, ''), COALESCE(updated_at, '')
                 FROM products
                 WHERE name LIKE ?1 OR COALESCE(classification, '') LIKE ?1 OR COALESCE(hsn_code, '') LIKE ?1
                 ORDER BY name ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![pattern], map_product_row)
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn list_contact_access(
        &self,
        contact_id: i64,
    ) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT user_id, contact_id, COALESCE(exclude_from_stats, 0), COALESCE(disable_duplex_export, 0)
                 FROM user_contact_access WHERE contact_id = ?1 ORDER BY user_id ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![contact_id], |r| {
                Ok(serde_json::json!({
                    "user_id": r.get::<_, String>(0)?,
                    "contact_id": r.get::<_, i64>(1)?,
                    "exclude_from_stats": r.get::<_, i32>(2)? != 0,
                    "disable_duplex_export": r.get::<_, i32>(3)? != 0,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn upsert_contact_access(
        &self,
        contact_id: i64,
        user_id: &str,
        exclude_from_stats: bool,
        disable_duplex_export: bool,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO user_contact_access (user_id, contact_id, exclude_from_stats, disable_duplex_export)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(user_id, contact_id) DO UPDATE SET
               exclude_from_stats = excluded.exclude_from_stats,
               disable_duplex_export = excluded.disable_duplex_export",
            params![
                user_id.trim(),
                contact_id,
                i32::from(exclude_from_stats),
                i32::from(disable_duplex_export),
            ],
        )
        .map_err(db_err)?;
        Ok(serde_json::json!({
            "user_id": user_id.trim(),
            "contact_id": contact_id,
            "exclude_from_stats": exclude_from_stats,
            "disable_duplex_export": disable_duplex_export
        }))
    }

    pub fn list_formulas(&self) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, product_id, COALESCE(batch_size, 0), COALESCE(uom, 'KG'), notes
                 FROM master_formulas ORDER BY id DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "name": r.get::<_, String>(1)?,
                    "product_id": r.get::<_, Option<i64>>(2)?,
                    "batch_size": r.get::<_, f64>(3)?,
                    "uom": r.get::<_, String>(4)?,
                    "notes": r.get::<_, Option<String>>(5)?,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_formula(
        &self,
        name: &str,
        product_id: Option<i64>,
        batch_size: f64,
        uom: &str,
        notes: Option<&str>,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO master_formulas (name, product_id, batch_size, uom, notes)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![name.trim(), product_id, batch_size, uom, notes],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "name": name.trim(),
            "product_id": product_id,
            "batch_size": batch_size,
            "uom": uom,
            "notes": notes
        }))
    }

    pub fn list_purchase_orders(&self) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, supplier_name, po_no, COALESCE(total_amount, 0), COALESCE(status, 'DRAFT')
                 FROM purchase_orders ORDER BY id DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "supplier_name": r.get::<_, String>(1)?,
                    "po_no": r.get::<_, String>(2)?,
                    "total_amount": r.get::<_, f64>(3)?,
                    "status": r.get::<_, String>(4)?,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_purchase_order(
        &self,
        supplier_name: &str,
        po_no: &str,
        total_amount: f64,
        status: &str,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO purchase_orders (supplier_name, po_no, total_amount, status)
             VALUES (?1, ?2, ?3, ?4)",
            params![supplier_name.trim(), po_no.trim(), total_amount, status],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "supplier_name": supplier_name.trim(),
            "po_no": po_no.trim(),
            "total_amount": total_amount,
            "status": status
        }))
    }

    pub fn list_vault_docs(&self) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, COALESCE(category, 'General'), file_ref, notes
                 FROM company_vault_documents ORDER BY id DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "title": r.get::<_, String>(1)?,
                    "category": r.get::<_, String>(2)?,
                    "file_ref": r.get::<_, Option<String>>(3)?,
                    "notes": r.get::<_, Option<String>>(4)?,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_vault_doc(
        &self,
        title: &str,
        category: &str,
        file_ref: Option<&str>,
        notes: Option<&str>,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO company_vault_documents (title, category, file_ref, notes)
             VALUES (?1, ?2, ?3, ?4)",
            params![title.trim(), category, file_ref, notes],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "title": title.trim(),
            "category": category,
            "file_ref": file_ref,
            "notes": notes
        }))
    }

    // ---- Parity Completion (refresh tokens, shipments, batch depletion, customer health, supplier payments) ----

    pub fn issue_refresh_token(&self, user_id: &str, role: &str) -> Result<String, DomainError> {
        let conn = self.lock()?;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let token = format!("rt_{user_id}_{nanos}");
        conn.execute(
            "INSERT INTO auth_refresh_tokens (token, user_id, role, revoked) VALUES (?1, ?2, ?3, 0)",
            params![token, user_id, role],
        )
        .map_err(db_err)?;
        Ok(token)
    }

    pub fn consume_and_rotate_refresh_token(
        &self,
        token: &str,
    ) -> Result<Option<(String, String, String)>, DomainError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(db_err)?;
        let row: Option<(String, String)> = tx
            .query_row(
                "SELECT user_id, role FROM auth_refresh_tokens WHERE token = ?1 AND revoked = 0",
                params![token],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        let Some((user_id, role)) = row else {
            return Ok(None);
        };
        tx.execute(
            "UPDATE auth_refresh_tokens SET revoked = 1 WHERE token = ?1",
            params![token],
        )
        .map_err(db_err)?;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let next_token = format!("rt_{user_id}_{nanos}_r");
        tx.execute(
            "INSERT INTO auth_refresh_tokens (token, user_id, role, revoked) VALUES (?1, ?2, ?3, 0)",
            params![next_token, user_id, role],
        )
        .map_err(db_err)?;
        tx.commit().map_err(db_err)?;
        Ok(Some((user_id, role, next_token)))
    }

    pub fn list_shipments(&self, customer_id: i64) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, customer_id, carrier, tracking_no, COALESCE(status, 'DISPATCHED'), notes
                 FROM shipments WHERE customer_id = ?1 ORDER BY id DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![customer_id], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "customer_id": r.get::<_, i64>(1)?,
                    "carrier": r.get::<_, Option<String>>(2)?,
                    "tracking_no": r.get::<_, Option<String>>(3)?,
                    "status": r.get::<_, String>(4)?,
                    "notes": r.get::<_, Option<String>>(5)?,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_shipment(
        &self,
        customer_id: i64,
        carrier: Option<&str>,
        tracking_no: Option<&str>,
        status: &str,
        notes: Option<&str>,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO shipments (customer_id, carrier, tracking_no, status, notes)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![customer_id, carrier, tracking_no, status, notes],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "customer_id": customer_id,
            "carrier": carrier,
            "tracking_no": tracking_no,
            "status": status,
            "notes": notes
        }))
    }

    pub fn deplete_batch(
        &self,
        batch_id: i64,
        qty: i64,
    ) -> Result<Option<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "UPDATE batches SET units_sold = COALESCE(units_sold, 0) + ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                params![qty, batch_id],
            )
            .map_err(db_err)?;
        if affected == 0 {
            return Ok(None);
        }
        let row: (i64, String, i64) = conn
            .query_row(
                "SELECT id, batch_no, COALESCE(units_sold, 0) FROM batches WHERE id = ?1",
                params![batch_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(db_err)?;
        Ok(Some(serde_json::json!({
            "id": row.0,
            "batch_no": row.1,
            "units_sold": row.2
        })))
    }

    pub fn get_customer_health(&self) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT c.id, c.name, COALESCE(c.opening_balance, 0),
                        COALESCE((SELECT SUM(grand_total) FROM invoices WHERE customer_id = c.id), 0),
                        COALESCE((SELECT SUM(amount) FROM payments WHERE customer_id = c.id AND type = 'PAYMENT'), 0),
                        COALESCE((SELECT SUM(credit_amount) FROM payments WHERE customer_id = c.id AND type = 'CREDIT_NOTE'), 0)
                 FROM contacts c
                 ORDER BY c.name ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                let id: i64 = r.get(0)?;
                let name: String = r.get(1)?;
                let opening: f64 = r.get(2)?;
                let invoiced: f64 = r.get(3)?;
                let paid: f64 = r.get(4)?;
                let credits: f64 = r.get(5)?;
                let due = opening + invoiced - paid - credits;
                let status = if due <= 0.0 {
                    "HEALTHY"
                } else if due <= invoiced * 0.5 {
                    "WATCH"
                } else {
                    "OVERDUE_RISK"
                };
                Ok(serde_json::json!({
                    "customer_id": id,
                    "customer_name": name,
                    "invoiced": invoiced,
                    "collected": paid + credits,
                    "current_due": due,
                    "health_status": status
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn list_supplier_payments(&self) -> Result<Vec<serde_json::Value>, DomainError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, supplier_name, amount, reference_no, payment_date
                 FROM supplier_payments ORDER BY id DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?,
                    "supplier_name": r.get::<_, String>(1)?,
                    "amount": r.get::<_, f64>(2)?,
                    "reference_no": r.get::<_, Option<String>>(3)?,
                    "payment_date": r.get::<_, Option<String>>(4)?,
                }))
            })
            .map_err(db_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_err)?;
        Ok(rows)
    }

    pub fn create_supplier_payment(
        &self,
        supplier_name: &str,
        amount: f64,
        reference_no: Option<&str>,
        payment_date: Option<&str>,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO supplier_payments (supplier_name, amount, reference_no, payment_date)
             VALUES (?1, ?2, ?3, ?4)",
            params![supplier_name.trim(), amount, reference_no, payment_date],
        )
        .map_err(db_err)?;
        let id = conn.last_insert_rowid();
        Ok(serde_json::json!({
            "id": id,
            "supplier_name": supplier_name.trim(),
            "amount": amount,
            "reference_no": reference_no,
            "payment_date": payment_date
        }))
    }

    // ---- Date-range Analytics & Idempotent Seeding ----

    pub fn get_analytics_range(
        &self,
        from: &str,
        to: &str,
    ) -> Result<serde_json::Value, DomainError> {
        let conn = self.lock()?;
        let (invoice_count, gross_sales): (i64, f64) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(grand_total), 0)
                 FROM invoices
                 WHERE substr(COALESCE(invoice_date, created_at), 1, 10) BETWEEN ?1 AND ?2",
                params![from, to],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        let (payment_count, total_collected): (i64, f64) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(amount), 0)
                 FROM payments
                 WHERE type = 'PAYMENT' AND substr(COALESCE(payment_date, created_at), 1, 10) BETWEEN ?1 AND ?2",
                params![from, to],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        Ok(serde_json::json!({
            "from": from,
            "to": to,
            "invoice_count": invoice_count,
            "gross_sales": gross_sales,
            "payment_count": payment_count,
            "total_collected": total_collected,
            "net_delta": gross_sales - total_collected
        }))
    }

    pub fn seed_category_ignore(&self, name: &str, meaning: &str) -> Result<bool, DomainError> {
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "INSERT OR IGNORE INTO categories (name, english_meaning) VALUES (?1, ?2)",
                params![name, meaning],
            )
            .map_err(db_err)?;
        Ok(affected > 0)
    }

    pub fn seed_setting_ignore(
        &self,
        key: &str,
        value: &str,
        setting_type: &str,
    ) -> Result<bool, DomainError> {
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "INSERT OR IGNORE INTO app_settings (id, setting_key, setting_value, setting_type) VALUES (?1, ?1, ?2, ?3)",
                params![key, value, setting_type],
            )
            .map_err(db_err)?;
        Ok(affected > 0)
    }

    pub fn seed_raw_material_ignore(
        &self,
        name: &str,
        mtype: &str,
        uom: &str,
        reorder_level: f64,
        hsn_code: &str,
    ) -> Result<bool, DomainError> {
        let conn = self.lock()?;
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM raw_materials WHERE name = ?1",
                params![name],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if exists > 0 {
            return Ok(false);
        }
        conn.execute(
            "INSERT INTO raw_materials (name, type, uom, current_stock, reorder_level, hsn_code)
             VALUES (?1, ?2, ?3, 0, ?4, ?5)",
            params![name, mtype, uom, reorder_level, hsn_code],
        )
        .map_err(db_err)?;
        Ok(true)
    }

    pub fn seed_deadline_ignore(
        &self,
        title: &str,
        due_date: &str,
        notes: &str,
    ) -> Result<bool, DomainError> {
        let conn = self.lock()?;
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM compliance_deadlines WHERE title = ?1",
                params![title],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if exists > 0 {
            return Ok(false);
        }
        conn.execute(
            "INSERT INTO compliance_deadlines (title, due_date, status, notes) VALUES (?1, ?2, 'PENDING', ?3)",
            params![title, due_date, notes],
        )
        .map_err(db_err)?;
        Ok(true)
    }

    pub fn seed_formula_ignore(
        &self,
        name: &str,
        batch_size: f64,
        uom: &str,
        notes: &str,
    ) -> Result<bool, DomainError> {
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "INSERT OR IGNORE INTO master_formulas (name, batch_size, uom, notes) VALUES (?1, ?2, ?3, ?4)",
                params![name, batch_size, uom, notes],
            )
            .map_err(db_err)?;
        Ok(affected > 0)
    }

    pub(crate) fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, DomainError> {
        self.conn.lock().map_err(|_| DomainError {
            code: "DB_LOCK_ERROR".to_string(),
            message: "Database mutex poisoned".to_string(),
        })
    }
}

fn is_strictly_prior(
    date_a: &str,
    created_a: &str,
    id_a: i64,
    date_b: &str,
    created_b: &str,
    id_b: Option<i64>,
) -> bool {
    let day_a = &date_a[..date_a.len().min(10)];
    let day_b = &date_b[..date_b.len().min(10)];
    if day_a < day_b {
        return true;
    }
    if day_a > day_b {
        return false;
    }
    if created_a < created_b {
        return true;
    }
    if created_a > created_b {
        return false;
    }
    match id_b {
        Some(id_b) => id_a < id_b,
        None => false,
    }
}

fn db_err(e: rusqlite::Error) -> DomainError {
    DomainError {
        code: "DB_ERROR".to_string(),
        message: e.to_string(),
    }
}

fn map_contact_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ContactRecord> {
    Ok(ContactRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        email: row.get(2)?,
        phone: row.get(3)?,
        address: row.get(4)?,
        gstin: row.get(5)?,
        licence_no: row.get(6)?,
        pan: row.get(7)?,
        opening_balance: row.get(8)?,
        exclude_from_stats: row.get::<_, i32>(9)? != 0,
        disable_duplex_export: row.get::<_, i32>(10)? != 0,
        notes: row.get(11)?,
        transport_preference: row.get(12)?,
        contact_type: row.get(13)?,
        active: row.get(14)?,
        ledger_token: row.get(15)?,
        created_at: row.get(16)?,
        updated_at: row.get(17)?,
    })
}

fn map_category_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CategoryRecord> {
    Ok(CategoryRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        english_meaning: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
    })
}

fn map_product_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProductRecord> {
    Ok(ProductRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        odia_name: row.get(2)?,
        category_id: row.get(3)?,
        classification: row.get(4)?,
        hsn_code: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

fn map_invoice_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<InvoiceRecord> {
    Ok(InvoiceRecord {
        id: row.get(0)?,
        customer_id: row.get(1)?,
        invoice_no: row.get(2)?,
        invoice_date: row.get(3)?,
        due_date: row.get(4)?,
        total_amount: row.get(5)?,
        total_discount: row.get(6)?,
        total_gst: row.get(7)?,
        round_off: row.get(8)?,
        grand_total: row.get(9)?,
        previous_due: row.get(10)?,
        notes: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

fn map_payment_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PaymentRecord> {
    Ok(PaymentRecord {
        id: row.get(0)?,
        customer_id: row.get(1)?,
        payment_type: row.get(2)?,
        amount: row.get(3)?,
        credit_amount: row.get(4)?,
        reason: row.get(5)?,
        payment_medium: row.get(6)?,
        reference_number: row.get(7)?,
        payment_date: row.get(8)?,
        invoice_id: row.get(9)?,
        notes: row.get(10)?,
        created_at: row.get(11)?,
    })
}

fn map_raw_material_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawMaterialRecord> {
    Ok(RawMaterialRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        odia_name: row.get(2)?,
        material_type: row.get(3)?,
        uom: row.get(4)?,
        current_stock: row.get(5)?,
        reorder_level: row.get(6)?,
        storage_location: row.get(7)?,
        hsn_code: row.get(8)?,
        shelf_life_months: row.get(9)?,
        is_active: row.get::<_, i32>(10)? != 0,
        notes: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}

fn map_staff_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StaffRecord> {
    Ok(StaffRecord {
        id: row.get(0)?,
        emp_code: row.get(1)?,
        full_name: row.get(2)?,
        department: row.get(3)?,
        designation: row.get(4)?,
        role_type: row.get(5)?,
        phone: row.get(6)?,
        email: row.get(7)?,
        status: row.get(8)?,
        is_authorized_signatory: row.get::<_, i32>(9)? != 0,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
    })
}

fn map_setting_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SettingRecord> {
    Ok(SettingRecord {
        setting_key: row.get(0)?,
        setting_value: row.get(1)?,
        setting_type: row.get(2)?,
        updated_at: row.get(3)?,
    })
}

pub(super) fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS contacts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            email TEXT,
            phone TEXT,
            address TEXT,
            gstin TEXT,
            licence_no TEXT,
            pan TEXT,
            total_sales REAL DEFAULT 0,
            avg_sales REAL DEFAULT 0,
            favorite_product_id INTEGER,
            reference_no TEXT,
            opening_balance REAL DEFAULT 0,
            exclude_from_stats INTEGER DEFAULT 0,
            notes TEXT,
            transport_preference TEXT,
            type TEXT DEFAULT 'Customer',
            active TEXT DEFAULT 'INACTIVE',
            last_activity DATETIME,
            disable_duplex_export INTEGER DEFAULT 0,
            ledger_token TEXT UNIQUE,
            last_portal_opened_at DATETIME,
            portal_open_count INTEGER DEFAULT 0,
            created_by_user_id TEXT,
            last_edited_by_user_id TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS user_contact_access (
            user_id TEXT NOT NULL,
            contact_id INTEGER NOT NULL,
            exclude_from_stats INTEGER DEFAULT 0,
            disable_duplex_export INTEGER DEFAULT 0,
            PRIMARY KEY (user_id, contact_id),
            FOREIGN KEY (contact_id) REFERENCES contacts(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS categories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            english_meaning TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS products (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            odia_name TEXT,
            category_id INTEGER NOT NULL,
            classification TEXT,
            hsn_code TEXT DEFAULT '30049011',
            created_by_user_id TEXT,
            last_edited_by_user_id TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (category_id) REFERENCES categories(id)
        );

        CREATE TABLE IF NOT EXISTS variants (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            product_id INTEGER NOT NULL,
            pack_size_value TEXT NOT NULL,
            pack_size_type TEXT NOT NULL,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (product_id) REFERENCES products(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS batches (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            variant_id INTEGER NOT NULL,
            batch_no TEXT NOT NULL,
            mrp REAL NOT NULL,
            mfg_date DATE,
            exp_date DATE,
            units_sold INTEGER DEFAULT 0,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (variant_id) REFERENCES variants(id) ON DELETE CASCADE,
            UNIQUE(variant_id, batch_no)
        );

        CREATE TABLE IF NOT EXISTS invoices (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            customer_id INTEGER NOT NULL,
            invoice_no TEXT NOT NULL,
            invoice_date DATETIME,
            due_date DATE,
            total_amount REAL DEFAULT 0,
            total_discount REAL DEFAULT 0,
            total_gst REAL DEFAULT 0,
            round_off REAL DEFAULT 0,
            grand_total REAL DEFAULT 0,
            previous_due REAL DEFAULT 0,
            notes TEXT,
            created_by_user_id TEXT,
            last_edited_by TEXT,
            last_edited_by_user_id TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (customer_id) REFERENCES contacts(id),
            UNIQUE(customer_id, invoice_no)
        );

        CREATE TABLE IF NOT EXISTS payments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            customer_id INTEGER NOT NULL,
            type TEXT NOT NULL CHECK(type IN ('PAYMENT', 'CREDIT_NOTE')),
            amount REAL,
            credit_amount REAL,
            reason TEXT,
            payment_medium TEXT,
            reference_number TEXT,
            payment_date DATE,
            invoice_id INTEGER,
            notes TEXT,
            attachment_data TEXT,
            created_by_user_id TEXT,
            last_edited_by_user_id TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (customer_id) REFERENCES contacts(id),
            FOREIGN KEY (invoice_id) REFERENCES invoices(id) ON DELETE SET NULL
        );

        CREATE TABLE IF NOT EXISTS ledger (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            customer_id INTEGER NOT NULL UNIQUE,
            current_due REAL DEFAULT 0,
            total_debit REAL DEFAULT 0,
            total_credit REAL DEFAULT 0,
            current_status TEXT DEFAULT 'SETTLED',
            total_bills INTEGER DEFAULT 0,
            total_payments INTEGER DEFAULT 0,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (customer_id) REFERENCES contacts(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS raw_materials (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            odia_name TEXT,
            type TEXT NOT NULL DEFAULT 'Botanical Herb',
            uom TEXT NOT NULL DEFAULT 'KG',
            current_stock REAL DEFAULT 0,
            reorder_level REAL DEFAULT 10,
            storage_location TEXT DEFAULT 'Godown Rack A-1',
            hsn_code TEXT DEFAULT '1211',
            shelf_life_months INTEGER DEFAULT 24,
            is_active INTEGER DEFAULT 1,
            notes TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS company_staff (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER,
            emp_code TEXT UNIQUE NOT NULL,
            full_name TEXT NOT NULL,
            department TEXT NOT NULL DEFAULT 'General',
            designation TEXT NOT NULL DEFAULT 'Staff',
            role_type TEXT NOT NULL DEFAULT 'Worker',
            phone TEXT,
            email TEXT,
            date_of_birth DATE,
            joining_date DATE,
            blood_group TEXT,
            emergency_contact TEXT,
            address TEXT,
            is_schedule_t_technical INTEGER DEFAULT 0,
            technical_reg_no TEXT,
            signature_data TEXT,
            signature_title TEXT,
            is_authorized_signatory INTEGER DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'ACTIVE',
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS app_settings (
            id TEXT PRIMARY KEY,
            setting_key TEXT NOT NULL UNIQUE,
            setting_value TEXT NOT NULL,
            setting_type TEXT DEFAULT 'string',
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS users (
            id TEXT PRIMARY KEY,
            username TEXT UNIQUE NOT NULL,
            password_hash TEXT,
            full_name TEXT,
            email TEXT,
            role TEXT DEFAULT 'worker',
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS invoice_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            invoice_id INTEGER NOT NULL,
            product_id INTEGER,
            variant_id INTEGER,
            batch_id INTEGER,
            qty INTEGER NOT NULL,
            rate REAL NOT NULL,
            gst_percent REAL DEFAULT 0,
            final_amount REAL DEFAULT 0,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (invoice_id) REFERENCES invoices(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS orders (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            customer_id INTEGER NOT NULL,
            order_number TEXT NOT NULL UNIQUE,
            status TEXT DEFAULT 'PENDING',
            total_amount REAL DEFAULT 0,
            order_notes TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (customer_id) REFERENCES contacts(id)
        );

        CREATE TABLE IF NOT EXISTS estimates (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            customer_id INTEGER NOT NULL,
            estimate_no TEXT NOT NULL UNIQUE,
            grand_total REAL DEFAULT 0,
            notes TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (customer_id) REFERENCES contacts(id)
        );

        CREATE TABLE IF NOT EXISTS manufacturing_bmr (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            batch_no TEXT NOT NULL UNIQUE,
            product_id INTEGER,
            product_name TEXT NOT NULL,
            target_qty REAL DEFAULT 0,
            status TEXT DEFAULT 'PLANNED',
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS company_compliances (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            license_name TEXT NOT NULL,
            license_no TEXT NOT NULL UNIQUE,
            authority TEXT,
            expiry_date DATE,
            status TEXT DEFAULT 'ACTIVE',
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS compliance_deadlines (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            due_date DATE NOT NULL,
            status TEXT DEFAULT 'PENDING',
            notes TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS master_formulas (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            product_id INTEGER,
            batch_size REAL DEFAULT 0,
            uom TEXT DEFAULT 'KG',
            notes TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS purchase_orders (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            supplier_name TEXT NOT NULL,
            po_no TEXT NOT NULL UNIQUE,
            total_amount REAL DEFAULT 0,
            status TEXT DEFAULT 'DRAFT',
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS company_vault_documents (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            category TEXT DEFAULT 'General',
            file_ref TEXT,
            notes TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS auth_refresh_tokens (
            token TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            role TEXT NOT NULL,
            revoked INTEGER DEFAULT 0,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS shipments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            customer_id INTEGER NOT NULL,
            carrier TEXT,
            tracking_no TEXT,
            status TEXT DEFAULT 'DISPATCHED',
            notes TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (customer_id) REFERENCES contacts(id)
        );

        CREATE TABLE IF NOT EXISTS supplier_payments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            supplier_name TEXT NOT NULL,
            amount REAL NOT NULL,
            reference_no TEXT,
            payment_date DATE,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS ledger_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            contact_id INTEGER,
            token TEXT,
            event_type TEXT NOT NULL DEFAULT 'view',
            source TEXT,
            metadata_json TEXT,
            ip_address TEXT,
            user_agent TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS customer_product_preferences (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            customer_name TEXT NOT NULL,
            product_name TEXT NOT NULL,
            preference_json TEXT NOT NULL,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(customer_name, product_name)
        );

        CREATE TABLE IF NOT EXISTS payment_links (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            link_code TEXT NOT NULL UNIQUE,
            customer_id INTEGER NOT NULL,
            amount REAL NOT NULL DEFAULT 0,
            description TEXT,
            status TEXT DEFAULT 'ACTIVE',
            claimed_utr TEXT,
            payer_name TEXT,
            claimed_amount REAL,
            claimed_notes TEXT,
            claimed_at DATETIME,
            settled_at DATETIME,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS customer_rolling_list (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            customer_id INTEGER NOT NULL,
            product_id INTEGER,
            product_name TEXT NOT NULL,
            pack_size TEXT,
            qty REAL DEFAULT 1,
            status TEXT DEFAULT 'ACTIVE',
            notes_json TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS order_manifests (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            share_token TEXT NOT NULL UNIQUE,
            title TEXT,
            status TEXT DEFAULT 'active',
            order_ids_json TEXT,
            submission_json TEXT,
            created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
            updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
        );",
    )?;

    migrate_legacy_order_columns(conn)?;

    conn.execute(
        "UPDATE ledger
         SET current_status = CASE
             WHEN current_due > 0.01 THEN 'OUTSTANDING'
             WHEN current_due < -0.01 THEN 'CREDIT_BALANCE'
             ELSE 'SETTLED'
         END
         WHERE current_status IN ('PENDING', 'CREDIT', 'OVERPAID', 'PAID', 'OUTSTANDING', 'SETTLED', 'CREDIT_BALANCE')",
        [],
    )?;
    Ok(())
}

fn migrate_legacy_order_columns(conn: &Connection) -> rusqlite::Result<()> {
    let columns = {
        let mut stmt = conn.prepare("PRAGMA table_info(orders)")?;
        let columns = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<Result<std::collections::HashSet<_>, _>>()?;
        columns
    };

    if columns.contains("order_no") && !columns.contains("order_number") {
        conn.execute_batch("ALTER TABLE orders RENAME COLUMN order_no TO order_number;")?;
    }
    if columns.contains("notes") && !columns.contains("order_notes") {
        conn.execute_batch("ALTER TABLE orders RENAME COLUMN notes TO order_notes;")?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_use_canonical_database_and_api_names() {
        let db = Database::open(":memory:").unwrap();
        {
            let conn = db.lock().unwrap();
            conn.execute("INSERT INTO contacts (name) VALUES (?1)", ["Test customer"])
                .unwrap();
        }

        let created = db
            .create_order(1, "ORD-TEST", "PENDING", 125.0, Some("Test note"))
            .unwrap();
        assert_eq!(created["order_number"], "ORD-TEST");
        assert_eq!(created["order_notes"], "Test note");

        let orders = db.list_orders().unwrap();
        assert_eq!(orders.len(), 1);
        assert_eq!(orders[0]["order_number"], "ORD-TEST");
        assert_eq!(orders[0]["order_notes"], "Test note");
    }

    #[test]
    fn migrates_legacy_order_column_names_without_losing_values() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE orders (id INTEGER PRIMARY KEY, order_no TEXT, notes TEXT);
             INSERT INTO orders (id, order_no, notes) VALUES (1, 'ORD-LEGACY', 'Kept note');",
        )
        .unwrap();

        migrate_legacy_order_columns(&conn).unwrap();

        let migrated: (String, String) = conn
            .query_row(
                "SELECT order_number, order_notes FROM orders WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            migrated,
            ("ORD-LEGACY".to_string(), "Kept note".to_string())
        );
    }

    #[test]
    fn list_estimates_supports_legacy_nodejs_schema_without_notes_column() {
        let db = Database::open(":memory:").unwrap();
        {
            let conn = db.lock().unwrap();
            conn.execute_batch(
                "DROP TABLE estimates;
                 CREATE TABLE estimates (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   estimate_no TEXT NOT NULL UNIQUE,
                   customer_id INTEGER,
                   party_name TEXT NOT NULL,
                   estimate_date DATE,
                   valid_until DATE,
                   subject TEXT,
                   products_json TEXT NOT NULL,
                   terms_json TEXT NOT NULL DEFAULT '[]',
                   total_amount REAL DEFAULT 0,
                   total_discount REAL DEFAULT 0,
                   total_sgst REAL DEFAULT 0,
                   total_cgst REAL DEFAULT 0,
                   round_off REAL DEFAULT 0,
                   grand_total REAL DEFAULT 0
                 );
                 INSERT INTO estimates (estimate_no, customer_id, party_name, subject, products_json, grand_total)
                 VALUES ('EST-LEGACY-1', NULL, 'Dacca Pharma', 'Quote', '[{\"name\":\"Item\"}]', 1234.5);",
            )
            .unwrap();
        }

        let estimates = db.list_estimates().unwrap();
        assert_eq!(estimates.len(), 1);
        assert_eq!(estimates[0]["estimate_no"], "EST-LEGACY-1");
        assert_eq!(estimates[0]["party_name"], "Dacca Pharma");
        assert_eq!(estimates[0]["grand_total"], 1234.5);
        assert_eq!(estimates[0]["products"][0]["name"], "Item");
    }

    #[test]
    fn legacy_nodejs_full_billing_schema_and_ledger_invariants() {
        let db = Database::open(":memory:").unwrap();
        {
            let conn = db.lock().unwrap();
            conn.execute_batch(
                "DROP TABLE IF EXISTS ledger;
                 DROP TABLE IF EXISTS payment_links;
                 DROP TABLE IF EXISTS estimates;
                 DROP TABLE IF EXISTS orders;
                 DROP TABLE IF EXISTS invoice_items;
                 DROP TABLE IF EXISTS payments;
                 DROP TABLE IF EXISTS invoices;
                 DROP TABLE IF EXISTS batches;
                 DROP TABLE IF EXISTS variants;
                 DROP TABLE IF EXISTS products;
                 DROP TABLE IF EXISTS categories;
                 DROP TABLE IF EXISTS contacts;

                 CREATE TABLE contacts (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   name TEXT NOT NULL,
                   email TEXT, phone TEXT, address TEXT, gstin TEXT,
                   licence_no TEXT, pan TEXT,
                   opening_balance REAL DEFAULT 0,
                   exclude_from_stats INTEGER DEFAULT 0,
                   disable_duplex_export INTEGER DEFAULT 0,
                   notes TEXT, transport_preference TEXT, type TEXT DEFAULT 'Customer',
                   active TEXT DEFAULT 'ACTIVE',
                   ledger_token TEXT,
                   created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
                   updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
                 );
                 CREATE TABLE categories (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   name TEXT NOT NULL UNIQUE,
                   description TEXT
                 );
                 CREATE TABLE products (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   name TEXT NOT NULL,
                   odia_name TEXT,
                   category_id INTEGER NOT NULL,
                   classification TEXT,
                   hsn_code TEXT DEFAULT '30049011',
                   created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
                   updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
                 );
                 CREATE TABLE variants (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   product_id INTEGER NOT NULL,
                   pack_size_value TEXT, pack_size_type TEXT
                 );
                 CREATE TABLE batches (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   variant_id INTEGER NOT NULL,
                   batch_no TEXT, mrp REAL DEFAULT 0,
                   mfg_date DATE, exp_date DATE, units_sold INTEGER DEFAULT 0
                 );
                 CREATE TABLE invoices (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   customer_id INTEGER NOT NULL,
                   invoice_no TEXT NOT NULL UNIQUE,
                   invoice_date DATE, due_date DATE,
                   total_amount REAL DEFAULT 0,
                   total_discount REAL DEFAULT 0,
                   total_gst REAL DEFAULT 0,
                   round_off REAL DEFAULT 0,
                   grand_total REAL DEFAULT 0,
                   previous_due REAL DEFAULT 0,
                   notes TEXT,
                   created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
                   updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
                 );
                 CREATE TABLE invoice_items (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   invoice_id INTEGER NOT NULL,
                   product_id INTEGER, variant_id INTEGER, batch_id INTEGER,
                   qty INTEGER NOT NULL, rate REAL NOT NULL,
                   gst_percent REAL DEFAULT 0, final_amount REAL DEFAULT 0
                 );
                 CREATE TABLE payments (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   customer_id INTEGER NOT NULL,
                   type TEXT NOT NULL,
                   amount REAL, credit_amount REAL,
                   reason TEXT, payment_medium TEXT, reference_number TEXT,
                   payment_date DATE, invoice_id INTEGER, notes TEXT,
                   created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
                   updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
                 );
                 CREATE TABLE orders (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   order_number TEXT UNIQUE NOT NULL,
                   customer_id INTEGER NOT NULL,
                   current_stage TEXT DEFAULT 'stage1',
                   order_date DATETIME DEFAULT CURRENT_TIMESTAMP,
                   order_notes TEXT, qc_date DATETIME, delivery_date DATETIME,
                   bill_reference TEXT, lr_no TEXT, lr_date DATE, transport TEXT,
                   cases INTEGER DEFAULT 1, total_amount REAL DEFAULT 0,
                   status TEXT DEFAULT 'pending',
                   created_at DATETIME DEFAULT CURRENT_TIMESTAMP
                 );
                 CREATE TABLE estimates (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   estimate_no TEXT NOT NULL UNIQUE,
                   customer_id INTEGER, party_name TEXT NOT NULL,
                   estimate_date DATE, valid_until DATE, subject TEXT,
                   products_json TEXT NOT NULL, terms_json TEXT NOT NULL DEFAULT '[]',
                   total_amount REAL DEFAULT 0, total_discount REAL DEFAULT 0,
                   total_sgst REAL DEFAULT 0, total_cgst REAL DEFAULT 0,
                   round_off REAL DEFAULT 0, grand_total REAL DEFAULT 0,
                   created_at DATETIME DEFAULT CURRENT_TIMESTAMP
                 );
                 CREATE TABLE ledger (
                   id INTEGER PRIMARY KEY AUTOINCREMENT,
                   customer_id INTEGER NOT NULL,
                   current_due REAL DEFAULT 0,
                   total_debit REAL DEFAULT 0,
                   total_credit REAL DEFAULT 0,
                   current_status TEXT DEFAULT 'PENDING',
                   total_bills INTEGER DEFAULT 0,
                   total_payments INTEGER DEFAULT 0,
                   created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
                   updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
                 );

                 INSERT INTO contacts (id, name, opening_balance, exclude_from_stats, ledger_token)
                 VALUES (1, 'Alpha Pharma', 1000.0, 0, 'TOK1'),
                        (2, 'Beta Store', 0.0, 0, 'TOK2');
                 INSERT INTO categories (id, name) VALUES (1, 'Ayurveda');
                 INSERT INTO products (id, name, category_id) VALUES (10, 'Chyawanprash', 1);
                 INSERT INTO variants (id, product_id, pack_size_value, pack_size_type) VALUES (100, 10, '500', 'g');
                 INSERT INTO batches (id, variant_id, batch_no, mrp) VALUES (1000, 100, 'B001', 250.0);
                 INSERT INTO invoices (id, customer_id, invoice_no, invoice_date, total_amount, total_discount, total_gst, round_off, grand_total)
                 VALUES (1, 1, 'INV-1', '2026-12-01', 5000.0, 200.0, 240.0, 0.0, 5040.0),
                        (2, 2, 'INV-2', '2026-12-02', 2000.0, 0.0, 0.0, 0.0, 2000.0);
                 INSERT INTO invoice_items (invoice_id, product_id, variant_id, batch_id, qty, rate, gst_percent, final_amount)
                 VALUES (1, 10, 100, 1000, 10, 500.0, 5.0, 5040.0);
                 INSERT INTO payments (id, customer_id, type, amount, credit_amount, payment_date, invoice_id, notes)
                 VALUES (1, 1, 'PAYMENT', 2500.0, 0.0, '2026-12-05', 1, 'Part pay'),
                        (2, 1, 'CREDIT_NOTE', 0.0, 540.0, '2026-12-06', 1, 'Return'),
                        (3, 2, 'PAYMENT', 500.0, 0.0, '2026-12-07', 2, 'Advance');
                 INSERT INTO orders (id, order_number, customer_id, status, total_amount, order_notes)
                 VALUES (1, 'ORD-1', 1, 'pending', 1500.0, 'Urgent');
                 INSERT INTO estimates (id, estimate_no, customer_id, party_name, products_json, grand_total)
                 VALUES (1, 'EST-1', 1, 'Alpha Pharma', '[{\"name\":\"Chyawanprash\"}]', 900.0);",
            )
            .unwrap();
        }

        // Every read query must succeed without SQLite column errors on legacy schema
        let contacts = db.list_contacts().unwrap();
        let products = db.list_products().unwrap();
        let invoices = db.list_invoices().unwrap();
        let items_map = db.list_all_invoice_items_map().unwrap();
        let payments = db.list_payments().unwrap();
        let orders = db.list_orders().unwrap();
        let estimates = db.list_estimates().unwrap();
        let recalc = db.recalculate_ledgers().unwrap();

        assert_eq!(contacts.len(), 2);
        assert_eq!(products.len(), 1);
        assert_eq!(invoices.len(), 2);
        assert_eq!(items_map.get(&1).map(|v| v.len()).unwrap_or(0), 1);
        assert_eq!(payments.len(), 3);
        assert_eq!(orders.len(), 1);
        assert_eq!(estimates.len(), 1);
        assert_eq!(recalc, 2);

        // Mathematical invariant:
        // Alpha closing due = 1000 (opening) + 5040 (invoice) - 2500 (payment) - 540 (credit note) = 3000.0
        // Beta closing due  = 0 (opening) + 2000 (invoice) - 500 (payment) = 1500.0
        let alpha_due: f64 = {
            let conn = db.lock().unwrap();
            conn.query_row("SELECT current_due FROM ledger WHERE customer_id = 1", [], |r| r.get(0)).unwrap()
        };
        let beta_due: f64 = {
            let conn = db.lock().unwrap();
            conn.query_row("SELECT current_due FROM ledger WHERE customer_id = 2", [], |r| r.get(0)).unwrap()
        };
        assert!((alpha_due - 3000.0).abs() < 0.01, "Alpha due mismatch: {alpha_due}");
        assert!((beta_due - 1500.0).abs() < 0.01, "Beta due mismatch: {beta_due}");
        assert!(((alpha_due + beta_due) - 4500.0).abs() < 0.01);
    }
}
