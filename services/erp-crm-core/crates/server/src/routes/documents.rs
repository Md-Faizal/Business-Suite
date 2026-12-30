//! Single-document PDF preview endpoints (`/api/v1/documents/*`).
//! Reuses native pure-Rust PDF renderers from `erp_documents::core_documents::pdf`.

use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use erp_documents::core_documents::pdf::{
    render_estimate_pdf, render_invoice_pdf, render_payment_voucher_pdf, EstimateRenderData,
    InvoiceProductItem, InvoiceRenderData, PaymentVoucherRenderData, VoucherType,
};
use erp_shared_kernel::DomainError;
use serde::Deserialize;
use serde_json::json;

use crate::AppState;

#[derive(Deserialize, Default)]
pub(crate) struct InvoicePreviewRequest {
    #[serde(alias = "invoiceId")]
    invoice_id: Option<i64>,
    #[serde(alias = "invoiceNo")]
    invoice_no: Option<String>,
}

#[derive(Deserialize, Default)]
pub(crate) struct PaymentPreviewRequest {
    #[serde(alias = "paymentId")]
    payment_id: Option<i64>,
}

#[derive(Deserialize, Default)]
struct OpeningBalancePreviewRequest {
    #[serde(alias = "customerId")]
    customer_id: Option<i64>,
    #[serde(alias = "customerName")]
    customer_name: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/documents/invoice/preview-pdf", post(preview_invoice_pdf))
        .route("/documents/estimate/preview-pdf", post(preview_estimate_pdf))
        .route("/documents/payment/preview-pdf", post(preview_payment_pdf))
        .route(
            "/documents/opening-balance/preview-pdf",
            post(preview_opening_balance_pdf),
        )
        .route(
            "/documents/opening-balance/pdf",
            get(get_opening_balance_pdf),
        )
}

fn pdf_response(bytes: Vec<u8>) -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/pdf"),
            (header::CACHE_CONTROL, "no-store"),
            (header::CONTENT_DISPOSITION, "inline"),
        ],
        bytes,
    )
        .into_response()
}

fn pdf_err(code: StatusCode, msg: impl Into<String>) -> Response {
    (
        code,
        Json(json!({
            "ok": false,
            "error": { "code": "PDF_RENDER_FAILED", "message": msg.into() }
        })),
    )
        .into_response()
}

fn load_app_settings_map(state: &AppState) -> HashMap<String, String> {
    state
        .db
        .list_settings()
        .unwrap_or_default()
        .into_iter()
        .map(|s| (s.setting_key, s.setting_value))
        .collect()
}

pub(crate) async fn preview_invoice_pdf(
    State(state): State<AppState>,
    Json(req): Json<InvoicePreviewRequest>,
) -> Response {
    let invoices = match state.db.list_invoices() {
        Ok(list) => list,
        Err(e) => return pdf_err(StatusCode::INTERNAL_SERVER_ERROR, e.message),
    };

    let invoice = invoices.into_iter().find(|inv| {
        if let Some(id) = req.invoice_id {
            if inv.id == id {
                return true;
            }
        }
        if let Some(ref no) = req.invoice_no {
            let trimmed = no.trim();
            if !trimmed.is_empty() && inv.invoice_no.eq_ignore_ascii_case(trimmed) {
                return true;
            }
        }
        false
    });

    let Some(inv) = invoice else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Invoice") })),
        )
            .into_response();
    };

    let contacts = state.db.list_contacts().unwrap_or_default();
    let contact = contacts.iter().find(|c| c.id == inv.customer_id);
    let raw_items = state.db.list_invoice_items(inv.id).unwrap_or_default();

    let products: Vec<InvoiceProductItem> = raw_items
        .into_iter()
        .map(|it| {
            let qty = it.get("qty").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let rate = it.get("rate").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let gst_pct = it.get("gst_percent").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let final_amt = it
                .get("final_amount")
                .and_then(|v| v.as_f64())
                .unwrap_or(qty * rate);
            let half_gst_pct = gst_pct / 2.0;
            let base = qty * rate;
            let half_gst_val = base * (half_gst_pct / 100.0);
            InvoiceProductItem {
                name: it
                    .get("product_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Item")
                    .to_string(),
                hsn: "30049011".to_string(),
                mfg: String::new(),
                pack: String::new(),
                batch_no: it
                    .get("batch_id")
                    .and_then(|v| v.as_i64())
                    .map(|id| id.to_string())
                    .unwrap_or_default(),
                exp_date: None,
                qty,
                free: 0.0,
                mrp: rate,
                rate,
                amount: base,
                dis1: 0.0,
                dis2: 0.0,
                sgst_per: half_gst_pct,
                sgst_val: half_gst_val,
                cgst_per: half_gst_pct,
                cgst_val: half_gst_val,
                final_amt,
                is_gold: false,
            }
        })
        .collect();

    let half_total_gst = inv.total_gst / 2.0;
    let data = InvoiceRenderData {
        invoice_no: inv.invoice_no,
        is_estimate: false,
        invoice_date: inv.invoice_date.or(Some(inv.created_at)),
        due_date: inv.due_date,
        order_no: None,
        order_date: None,
        lr_no: None,
        lr_date: None,
        transport: None,
        cases: None,
        party_name: contact
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Unknown".to_string()),
        address: contact
            .and_then(|c| c.address.clone())
            .unwrap_or_default(),
        phone: contact.and_then(|c| c.phone.clone()).unwrap_or_default(),
        licence_no: String::new(),
        pan: String::new(),
        gstin: contact.and_then(|c| c.gstin.clone()).unwrap_or_default(),
        total_amount: inv.total_amount,
        total_discount: inv.total_discount,
        total_sgst: half_total_gst,
        total_cgst: half_total_gst,
        round_off: inv.round_off,
        grand_total: inv.grand_total,
        previous_due: inv.previous_due,
        products,
        duplex_print: false,
        export_mode: false,
        app_settings: load_app_settings_map(&state),
        customer_ledger_token: contact.and_then(|c| c.ledger_token.clone()),
        invoice_ledger_ref: None,
        customer_id: Some(inv.customer_id),
        i_customer_id: Some(inv.customer_id),
        bank_account_holder: None,
        bank_account_number: None,
        bank_ifsc: None,
        bank_branch: None,
    };

    match render_invoice_pdf(&data) {
        Ok(bytes) => pdf_response(bytes),
        Err(err) => pdf_err(StatusCode::INTERNAL_SERVER_ERROR, err),
    }
}

async fn preview_estimate_pdf(
    State(state): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    let mut data: EstimateRenderData = match serde_json::from_value(payload) {
        Ok(d) => d,
        Err(e) => {
            return pdf_err(
                StatusCode::BAD_REQUEST,
                format!("Invalid estimate payload: {e}"),
            );
        }
    };
    if data.app_settings.is_empty() {
        data.app_settings = load_app_settings_map(&state);
    }
    match render_estimate_pdf(&data) {
        Ok(bytes) => pdf_response(bytes),
        Err(err) => pdf_err(StatusCode::INTERNAL_SERVER_ERROR, err),
    }
}

pub(crate) async fn preview_payment_pdf(
    State(state): State<AppState>,
    Json(req): Json<PaymentPreviewRequest>,
) -> Response {
    let Some(payment_id) = req.payment_id else {
        return pdf_err(StatusCode::BAD_REQUEST, "payment_id is required");
    };
    let payments = match state.db.list_payments() {
        Ok(list) => list,
        Err(e) => return pdf_err(StatusCode::INTERNAL_SERVER_ERROR, e.message),
    };
    let Some(p) = payments.into_iter().find(|item| item.id == payment_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Payment") })),
        )
            .into_response();
    };

    let contacts = state.db.list_contacts().unwrap_or_default();
    let contact = contacts.iter().find(|c| c.id == p.customer_id);
    let is_credit = p.payment_type.eq_ignore_ascii_case("CREDIT_NOTE");
    let amount = if is_credit && p.credit_amount > 0.0 {
        p.credit_amount
    } else {
        p.amount
    };

    let data = PaymentVoucherRenderData {
        voucher_type: if is_credit {
            VoucherType::CreditNote
        } else {
            VoucherType::PaymentReceipt
        },
        reference_number: p
            .reference_number
            .unwrap_or_else(|| format!("{}-{}", if is_credit { "CN" } else { "PAY" }, p.id)),
        payment_date: p.payment_date.unwrap_or(p.created_at),
        customer_name: contact
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Unknown".to_string()),
        customer_gstin: contact.and_then(|c| c.gstin.clone()).unwrap_or_default(),
        customer_licence_no: String::new(),
        customer_pan: String::new(),
        customer_phone: contact.and_then(|c| c.phone.clone()).unwrap_or_default(),
        customer_address: contact
            .and_then(|c| c.address.clone())
            .unwrap_or_default(),
        amount,
        payment_method: p.payment_medium.unwrap_or_else(|| "Cash".to_string()),
        linked_invoice_no: p.invoice_id.map(|id| format!("INV-{id}")),
        linked_invoice_amount: None,
        current_outstanding_due: None,
        account_status: None,
        aging_days: None,
        due_percentage: None,
        settlement_percentage: None,
        total_billed_amount: None,
        total_settled_amount: None,
        overdue_since_date: None,
        export_mode: false,
        due_bills: vec![],
        remarks: p.notes.or(p.reason),
        customer_ledger_token: contact.and_then(|c| c.ledger_token.clone()),
        customer_id: Some(p.customer_id),
        app_settings: load_app_settings_map(&state),
    };

    match render_payment_voucher_pdf(&data) {
        Ok(bytes) => pdf_response(bytes),
        Err(err) => pdf_err(StatusCode::INTERNAL_SERVER_ERROR, err),
    }
}

async fn get_opening_balance_pdf(
    State(state): State<AppState>,
    Query(req): Query<OpeningBalancePreviewRequest>,
) -> Response {
    preview_opening_balance_pdf(State(state), Json(req)).await
}

async fn preview_opening_balance_pdf(
    State(state): State<AppState>,
    Json(req): Json<OpeningBalancePreviewRequest>,
) -> Response {
    let contacts = match state.db.list_contacts() {
        Ok(list) => list,
        Err(e) => return pdf_err(StatusCode::INTERNAL_SERVER_ERROR, e.message),
    };

    let contact = contacts.into_iter().find(|c| {
        if let Some(id) = req.customer_id {
            if c.id == id {
                return true;
            }
        }
        if let Some(ref name) = req.customer_name {
            let trimmed = name.trim();
            if !trimmed.is_empty() && c.name.trim().eq_ignore_ascii_case(trimmed) {
                return true;
            }
        }
        false
    });

    let Some(c) = contact else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": DomainError::not_found("Customer") })),
        )
            .into_response();
    };

    let data = PaymentVoucherRenderData {
        voucher_type: VoucherType::OpeningBalance,
        reference_number: format!("OB-{}", c.id),
        payment_date: c.created_at,
        customer_name: c.name,
        customer_gstin: c.gstin.unwrap_or_default(),
        customer_licence_no: String::new(),
        customer_pan: String::new(),
        customer_phone: c.phone.unwrap_or_default(),
        customer_address: c.address.unwrap_or_default(),
        amount: c.opening_balance,
        payment_method: "Opening Balance".to_string(),
        linked_invoice_no: None,
        linked_invoice_amount: None,
        current_outstanding_due: Some(c.opening_balance),
        account_status: None,
        aging_days: None,
        due_percentage: None,
        settlement_percentage: None,
        total_billed_amount: None,
        total_settled_amount: None,
        overdue_since_date: None,
        export_mode: false,
        due_bills: vec![],
        remarks: Some("Opening balance statement".to_string()),
        customer_ledger_token: c.ledger_token,
        customer_id: Some(c.id),
        app_settings: load_app_settings_map(&state),
    };

    match render_payment_voucher_pdf(&data) {
        Ok(bytes) => pdf_response(bytes),
        Err(err) => pdf_err(StatusCode::INTERNAL_SERVER_ERROR, err),
    }
}
