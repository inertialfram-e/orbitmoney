use crate::json::Json;

#[derive(Debug, Clone)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub institution: String,
    pub account_type: String,
    pub balance_cents: i64,
    pub currency: String,
    pub mask: Option<String>,
    pub sync_source: String,
    pub external_id: Option<String>,
    pub updated_at: String,
}

impl Account {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("id", Json::s(&self.id)),
            ("name", Json::s(&self.name)),
            ("institution", Json::s(&self.institution)),
            ("account_type", Json::s(&self.account_type)),
            ("balance_cents", Json::Int(self.balance_cents)),
            ("currency", Json::s(&self.currency)),
            ("mask", Json::opt_str(self.mask.clone())),
            ("sync_source", Json::s(&self.sync_source)),
            ("external_id", Json::opt_str(self.external_id.clone())),
            ("updated_at", Json::s(&self.updated_at)),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct Transaction {
    pub id: String,
    pub account_id: String,
    pub account_name: Option<String>,
    pub date: String,
    pub merchant: String,
    pub raw_description: String,
    pub amount_cents: i64,
    pub category: String,
    pub is_recurring: bool,
    pub recurring_id: Option<String>,
    pub pending: bool,
    pub notes: Option<String>,
    pub fingerprint: String,
    pub created_at: String,
}

impl Transaction {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("id", Json::s(&self.id)),
            ("account_id", Json::s(&self.account_id)),
            ("account_name", Json::opt_str(self.account_name.clone())),
            ("date", Json::s(&self.date)),
            ("merchant", Json::s(&self.merchant)),
            ("raw_description", Json::s(&self.raw_description)),
            ("amount_cents", Json::Int(self.amount_cents)),
            ("category", Json::s(&self.category)),
            ("is_recurring", Json::Bool(self.is_recurring)),
            ("recurring_id", Json::opt_str(self.recurring_id.clone())),
            ("pending", Json::Bool(self.pending)),
            ("notes", Json::opt_str(self.notes.clone())),
            ("created_at", Json::s(&self.created_at)),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct RecurringItem {
    pub id: String,
    pub merchant: String,
    pub category: String,
    pub cadence: String,
    pub avg_amount_cents: i64,
    pub last_amount_cents: i64,
    pub prev_amount_cents: Option<i64>,
    pub price_hike_cents: i64,
    pub price_hike_pct: f64,
    pub last_date: String,
    pub next_expected_date: String,
    pub annual_cost_cents: i64,
    pub confidence: f64,
    pub occurrences: i64,
    pub status: String,
    pub saved_annual_cents: i64,
    pub provider_slug: Option<String>,
    pub is_income: bool,
    pub duplicate_group: Option<String>,
}

impl RecurringItem {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("id", Json::s(&self.id)),
            ("merchant", Json::s(&self.merchant)),
            ("category", Json::s(&self.category)),
            ("cadence", Json::s(&self.cadence)),
            ("avg_amount_cents", Json::Int(self.avg_amount_cents)),
            ("last_amount_cents", Json::Int(self.last_amount_cents)),
            ("prev_amount_cents", Json::opt_i64(self.prev_amount_cents)),
            ("price_hike_cents", Json::Int(self.price_hike_cents)),
            (
                "price_hike_pct",
                Json::Float((self.price_hike_pct * 10.0).round() / 10.0),
            ),
            ("last_date", Json::s(&self.last_date)),
            ("next_expected_date", Json::s(&self.next_expected_date)),
            ("annual_cost_cents", Json::Int(self.annual_cost_cents)),
            (
                "confidence",
                Json::Float((self.confidence * 100.0).round() / 100.0),
            ),
            ("occurrences", Json::Int(self.occurrences)),
            ("status", Json::s(&self.status)),
            ("saved_annual_cents", Json::Int(self.saved_annual_cents)),
            ("provider_slug", Json::opt_str(self.provider_slug.clone())),
            ("is_income", Json::Bool(self.is_income)),
            (
                "duplicate_group",
                Json::opt_str(self.duplicate_group.clone()),
            ),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct Budget {
    pub id: String,
    pub category: String,
    pub monthly_limit_cents: i64,
    pub spent_cents: i64,
    pub remaining_cents: i64,
    pub pct_used: f64,
    pub pace_status: String,
}

impl Budget {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("id", Json::s(&self.id)),
            ("category", Json::s(&self.category)),
            ("monthly_limit_cents", Json::Int(self.monthly_limit_cents)),
            ("spent_cents", Json::Int(self.spent_cents)),
            ("remaining_cents", Json::Int(self.remaining_cents)),
            (
                "pct_used",
                Json::Float((self.pct_used * 10.0).round() / 10.0),
            ),
            ("pace_status", Json::s(&self.pace_status)),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct CategoryRule {
    pub id: String,
    pub pattern: String,
    pub category: String,
    pub priority: i64,
}

impl CategoryRule {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("id", Json::s(&self.id)),
            ("pattern", Json::s(&self.pattern)),
            ("category", Json::s(&self.category)),
            ("priority", Json::Int(self.priority)),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct SavingsGoal {
    pub id: String,
    pub name: String,
    pub target_cents: i64,
    pub current_cents: i64,
    pub target_date: Option<String>,
    pub monthly_contribution_cents: i64,
    pub color: String,
}

impl SavingsGoal {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("id", Json::s(&self.id)),
            ("name", Json::s(&self.name)),
            ("target_cents", Json::Int(self.target_cents)),
            ("current_cents", Json::Int(self.current_cents)),
            ("target_date", Json::opt_str(self.target_date.clone())),
            (
                "monthly_contribution_cents",
                Json::Int(self.monthly_contribution_cents),
            ),
            ("color", Json::s(&self.color)),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct AlertItem {
    pub id: String,
    pub kind: String,
    pub severity: String,
    pub title: String,
    pub detail: String,
    pub amount_cents: Option<i64>,
    pub action_label: Option<String>,
    pub target_id: Option<String>,
}

impl AlertItem {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("id", Json::s(&self.id)),
            ("kind", Json::s(&self.kind)),
            ("severity", Json::s(&self.severity)),
            ("title", Json::s(&self.title)),
            ("detail", Json::s(&self.detail)),
            ("amount_cents", Json::opt_i64(self.amount_cents)),
            ("action_label", Json::opt_str(self.action_label.clone())),
            ("target_id", Json::opt_str(self.target_id.clone())),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct ProviderGuide {
    pub slug: String,
    pub name: String,
    pub category: String,
    pub cancel_url: String,
    pub support_phone: Option<String>,
    pub support_email: Option<String>,
    pub difficulty: String,
    pub negotiable: bool,
    pub avg_savings_pct: Option<i64>,
    pub steps: Vec<String>,
    pub negotiation_tips: Vec<String>,
}

impl ProviderGuide {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("slug", Json::s(&self.slug)),
            ("name", Json::s(&self.name)),
            ("category", Json::s(&self.category)),
            ("cancel_url", Json::s(&self.cancel_url)),
            ("support_phone", Json::opt_str(self.support_phone.clone())),
            ("support_email", Json::opt_str(self.support_email.clone())),
            ("difficulty", Json::s(&self.difficulty)),
            ("negotiable", Json::Bool(self.negotiable)),
            ("avg_savings_pct", Json::opt_i64(self.avg_savings_pct)),
            ("steps", Json::arr(self.steps.iter().map(Json::s).collect())),
            (
                "negotiation_tips",
                Json::arr(self.negotiation_tips.iter().map(Json::s).collect()),
            ),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct GenerateScriptRequest {
    pub provider_name: String,
    pub mode: String,
    pub customer_name: Option<String>,
    pub account_email: Option<String>,
    pub current_monthly_cents: Option<i64>,
    pub previous_monthly_cents: Option<i64>,
    pub competitor_offer: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct GeneratedScriptResponse {
    pub subject: String,
    pub body: String,
    pub mailto_url: Option<String>,
    pub checklist: Vec<String>,
}

impl GeneratedScriptResponse {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("subject", Json::s(&self.subject)),
            ("body", Json::s(&self.body)),
            ("mailto_url", Json::opt_str(self.mailto_url.clone())),
            (
                "checklist",
                Json::arr(self.checklist.iter().map(Json::s).collect()),
            ),
        ])
    }
}
