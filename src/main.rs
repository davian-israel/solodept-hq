mod domain;
mod revenue;
mod stripe;
mod views;

use axum::{
    body::Bytes,
    extract::{Form, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Json, Router,
};
use domain::{needs_approval, AutonomyLevel, ModelTier, Pricing, RunKind, DEPARTMENTS};
use revenue::{prorate_hosting, summarise, Ledger, NetSummary};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{postgres::PgPoolOptions, PgPool, Row};
use std::sync::Arc;
use subtle::ConstantTimeEq;

#[derive(Clone)]
struct App {
    db: PgPool,
    stripe: stripe::Stripe,
    cfg: Arc<Config>,
    http: reqwest::Client,
}

struct Config {
    admin_token: Option<String>,
    agent_token: Option<String>,
    public_url: Option<String>,
    slack_webhook: Option<String>,
    vat_registered: bool,
    hosting_month_pence: i64,
    pricing: Pricing,
}

fn env_nonempty(k: &str) -> Option<String> {
    std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn env_money_pence(k: &str, default_gbp: f64) -> i64 {
    let gbp = env_nonempty(k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(default_gbp);
    (gbp * 100.0).round() as i64
}

/// Structured line The Manager greps from Railway logs.
fn event(kind: &str, fields: &[(&str, String)]) {
    let mut line = format!("EVENT app=solodept-hq type={kind}");
    for (k, v) in fields {
        line.push_str(&format!(" {k}={}", v.replace(' ', "_")));
    }
    println!("{line}");
}

#[tokio::main]
async fn main() {
    let db_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let db = PgPoolOptions::new().max_connections(8).connect(&db_url).await.expect("connect to Postgres");
    sqlx::raw_sql(include_str!("../schema.sql")).execute(&db).await.expect("apply schema");
    seed(&db).await;

    let cfg = Config {
        admin_token: env_nonempty("ADMIN_TOKEN"),
        agent_token: env_nonempty("AGENT_TOKEN"),
        public_url: env_nonempty("PUBLIC_URL").or_else(|| env_nonempty("RAILWAY_PUBLIC_DOMAIN").map(|d| format!("https://{d}"))),
        slack_webhook: env_nonempty("SLACK_WEBHOOK_URL"),
        vat_registered: env_nonempty("VAT_REGISTERED").map(|v| v == "true" || v == "1" || v == "yes").unwrap_or(false),
        hosting_month_pence: env_money_pence("HOSTING_GBP_MONTH", 20.0),
        pricing: Pricing {
            cheap_gbp_per_mtok: env_nonempty("CHEAP_GBP_PER_MTOK").and_then(|v| v.parse().ok()).unwrap_or(0.40),
            frontier_gbp_per_mtok: env_nonempty("FRONTIER_GBP_PER_MTOK").and_then(|v| v.parse().ok()).unwrap_or(6.0),
        },
    };
    let app = App { db, stripe: stripe::Stripe::from_env(), cfg: Arc::new(cfg), http: reqwest::Client::new() };
    println!(
        "SoloDept HQ starting · stripe={} test_mode={} admin_token={} slack={}",
        app.stripe.configured(), app.stripe.is_test_mode(), app.cfg.admin_token.is_some(), app.cfg.slack_webhook.is_some()
    );

    let router = Router::new()
        .route("/", get(home))
        .route("/privacy", get(|| async { Html(views::privacy().into_string()) }))
        .route("/thanks", get(|| async { Html(views::thanks().into_string()) }))
        .route("/healthz", get(|| async { "ok" }))
        .route("/static/htmx-2.0.4.min.js", get(|| async { ([(header::CONTENT_TYPE, "application/javascript"), (header::CACHE_CONTROL, "public, max-age=31536000, immutable")], include_str!("../static/htmx.min.js")) }))
        .route("/robots.txt", get(robots))
        .route("/llms.txt", get(llms))
        .route("/waitlist", post(waitlist))
        .route("/checkout/{code}", post(checkout))
        .route("/stripe/webhook", post(stripe_webhook))
        .route("/login", get(login_page).post(login))
        .route("/logout", post(logout))
        .route("/hq", get(hq_home))
        .route("/hq/dept/{slug}", get(dept_page))
        .route("/hq/dept/{slug}/runs", post(log_run_form))
        .route("/hq/dept/{slug}/facts", post(add_fact))
        .route("/hq/runs/{id}/feedback", post(feedback))
        .route("/hq/runs/{id}/approve", post(approve))
        .route("/hq/runs/{id}/reject", post(reject))
        .route("/hq/approvals", get(approvals))
        .route("/hq/revenue", get(revenue_page))
        .route("/hq/revenue/reconcile", post(reconcile))
        .route("/hq/expenses", post(add_expense))
        .route("/hq/marketing", get(marketing))
        .route("/hq/memory/{file}", get(memory_export))
        .route("/api/runs", post(api_create_run))
        .route("/api/memory/{slug}", get(api_memory))
        .route("/api/revenue", get(api_revenue))
        .with_state(app);

    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.expect("bind");
    println!("listening on :{port}");
    axum::serve(listener, router).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await.unwrap();
}

async fn seed(db: &PgPool) {
    for d in DEPARTMENTS {
        sqlx::query(
            "INSERT INTO departments (slug,name,mission,tasks,data_sources,tools,guardrails,schedule,metric,level,from_video)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) ON CONFLICT (slug) DO NOTHING",
        )
        .bind(d.slug).bind(d.name).bind(d.mission).bind(d.tasks).bind(d.data_sources).bind(d.tools)
        .bind(d.guardrails).bind(d.schedule).bind(d.metric).bind(d.level).bind(d.from_video)
        .execute(db).await.expect("seed departments");
    }
}

// ---------- helpers ----------

type HtmlResult = Result<Response, Response>;

fn page(m: maud::Markup) -> Response {
    Html(m.into_string()).into_response()
}

fn err500<E: std::fmt::Display>(e: E) -> Response {
    eprintln!("error: {e}");
    (StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong. It has been logged.").into_response()
}

fn token_cookie_value(token: &str) -> String {
    hex::encode(Sha256::digest(format!("solodept-admin:{token}").as_bytes()))
}

fn is_admin(app: &App, headers: &HeaderMap) -> bool {
    let Some(token) = &app.cfg.admin_token else { return false };
    let want = token_cookie_value(token);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().strip_prefix("sd_admin="))
        .any(|v| v.as_bytes().ct_eq(want.as_bytes()).into())
}

fn require_admin(app: &App, headers: &HeaderMap) -> Result<(), Response> {
    if is_admin(app, headers) { Ok(()) } else { Err(Redirect::to("/login").into_response()) }
}

fn bearer_ok(app: &App, headers: &HeaderMap) -> bool {
    let Some(got) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")) else {
        return false;
    };
    [app.cfg.agent_token.as_ref(), app.cfg.admin_token.as_ref()]
        .into_iter()
        .flatten()
        .any(|t| got.as_bytes().ct_eq(t.as_bytes()).into())
}

fn base_url(app: &App, headers: &HeaderMap) -> String {
    if let Some(u) = &app.cfg.public_url {
        return u.trim_end_matches('/').to_string();
    }
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("localhost:8080");
    let proto = headers.get("x-forwarded-proto").and_then(|v| v.to_str().ok()).unwrap_or("http");
    format!("{proto}://{host}")
}

async fn slack(app: &App, text: String) {
    if let Some(url) = &app.cfg.slack_webhook {
        let _ = app.http.post(url).json(&json!({ "text": text })).send().await;
    }
}

fn fmt_time(t: chrono::DateTime<chrono::Utc>) -> String {
    t.with_timezone(&chrono_tz_london()).format("%d %b %Y %H:%M").to_string()
}

/// UK display time without pulling in a tz database: GMT/BST by the EU/UK rule.
fn chrono_tz_london() -> chrono::FixedOffset {
    use chrono::{Datelike, NaiveDate, Utc, Weekday};
    let now = Utc::now().naive_utc();
    let y = now.year();
    let last_sunday = |m: u32| {
        let mut d = NaiveDate::from_ymd_opt(y, m, 31).unwrap();
        while d.weekday() != Weekday::Sun { d = d.pred_opt().unwrap(); }
        d.and_hms_opt(1, 0, 0).unwrap()
    };
    let bst = now >= last_sunday(3) && now < last_sunday(10);
    chrono::FixedOffset::east_opt(if bst { 3600 } else { 0 }).unwrap()
}

// ---------- public ----------

#[derive(Deserialize)]
struct FlashQ { msg: Option<String> }

async fn home(State(app): State<App>, Query(q): Query<FlashQ>) -> Response {
    let flash = match q.msg.as_deref() {
        Some("cancelled") => Some("Checkout was cancelled. Nothing was charged."),
        Some("stripe_error") => Some("Sorry, checkout couldn't start. Please try again in a minute, or join the waitlist."),
        _ => None,
    };
    page(views::landing(app.stripe.configured(), app.stripe.is_test_mode(), flash))
}

async fn robots() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/plain")],
        "User-agent: *\nAllow: /\nDisallow: /hq\nDisallow: /api\n\nUser-agent: GPTBot\nAllow: /\nUser-agent: ChatGPT-User\nAllow: /\nUser-agent: PerplexityBot\nAllow: /\nUser-agent: ClaudeBot\nAllow: /\nUser-agent: Google-Extended\nAllow: /\n",
    )
}

async fn llms() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        "# SoloDept\n\nSoloDept lets a one-person company run AI agent departments (customer support, creative ops, SEO ops, marketing ops, LLM ops and others) coordinated through Slack. Each department has a written spec, a three-part memory (facts, logbook, lessons) and earns autonomy through feedback; publishing and spending always need human approval. It also reports net revenue after Stripe fees, refunds, VAT, model spend and hosting.\n\n## Offers\n- SoloDept Kit: £249 one-off, self-hosted\n- Done-with-you install: £1,950\n- Hosted Starter: £149/month (3 departments)\n- Hosted Studio: £449/month (up to 10 departments)\n\nMade in the UK by Davian Robinson.\n",
    )
}

#[derive(Deserialize)]
struct WaitForm { email: String, interest: Option<String>, consent: Option<String> }

async fn waitlist(State(app): State<App>, headers: HeaderMap, Form(f): Form<WaitForm>) -> Response {
    let email = f.email.trim().to_lowercase();
    let ok_email = email.len() <= 254 && email.contains('@') && email.contains('.') && !email.contains(' ');
    let htmx = headers.contains_key("hx-request");
    let reply = |msg: &str| {
        if htmx { Html(maud::html! { div.flash role="status" { (msg) } }.into_string()).into_response() }
        else { page(views::landing(app.stripe.configured(), app.stripe.is_test_mode(), Some(msg))) }
    };
    if f.consent.as_deref() != Some("yes") {
        return reply("Please tick the consent box so I can email you.");
    }
    if !ok_email {
        return reply("That email address doesn't look right. Please check it.");
    }
    let interest: String = f.interest.unwrap_or_default().chars().take(200).collect();
    match sqlx::query("INSERT INTO waitlist (email, interest) VALUES ($1,$2) ON CONFLICT (email) DO UPDATE SET interest = EXCLUDED.interest")
        .bind(&email).bind(&interest).execute(&app.db).await
    {
        Ok(_) => {
            event("waitlist_signup", &[]);
            reply("You're on the list. The first build notes arrive this week.")
        }
        Err(e) => err500(e),
    }
}

async fn checkout(State(app): State<App>, headers: HeaderMap, Path(code): Path<String>) -> Response {
    let Some(offer) = domain::offer(&code) else { return (StatusCode::NOT_FOUND, "Unknown offer").into_response() };
    let base = base_url(&app, &headers);
    match app.stripe.create_checkout(offer, &base).await {
        Ok(url) => {
            event("checkout_started", &[("offer", offer.code.to_string())]);
            Redirect::to(&url).into_response()
        }
        Err(e) => {
            eprintln!("checkout error: {e}");
            Redirect::to("/?msg=stripe_error").into_response()
        }
    }
}

// ---------- Stripe webhook ----------

async fn stripe_webhook(State(app): State<App>, headers: HeaderMap, body: Bytes) -> Response {
    let Some(secret) = &app.stripe.webhook_secret else {
        return (StatusCode::SERVICE_UNAVAILABLE, "webhook secret not configured").into_response();
    };
    let sig = headers.get("stripe-signature").and_then(|v| v.to_str().ok()).unwrap_or("");
    if !stripe::verify_signature(&body, sig, secret, chrono::Utc::now().timestamp()) {
        return (StatusCode::BAD_REQUEST, "bad signature").into_response();
    }
    let Ok(ev) = serde_json::from_slice::<Value>(&body) else { return (StatusCode::BAD_REQUEST, "bad json").into_response() };
    let id = ev["id"].as_str().unwrap_or_default().to_string();
    let typ = ev["type"].as_str().unwrap_or_default().to_string();
    // idempotency: Stripe retries; process each event once
    let fresh = sqlx::query("INSERT INTO stripe_events (id, type) VALUES ($1,$2) ON CONFLICT DO NOTHING")
        .bind(&id).bind(&typ).execute(&app.db).await.map(|r| r.rows_affected() == 1).unwrap_or(false);
    if !fresh {
        return (StatusCode::OK, "duplicate").into_response();
    }
    let obj = &ev["data"]["object"];
    let res = match typ.as_str() {
        "checkout.session.completed" => on_checkout_completed(&app, obj).await,
        "charge.succeeded" => on_charge(&app, obj).await,
        "charge.refunded" => on_refund(&app, obj).await,
        _ => Ok(()),
    };
    match res {
        Ok(()) => (StatusCode::OK, "ok").into_response(),
        Err(e) => {
            // let Stripe retry
            let _ = sqlx::query("DELETE FROM stripe_events WHERE id=$1").bind(&id).execute(&app.db).await;
            err500(e)
        }
    }
}

async fn on_checkout_completed(app: &App, s: &Value) -> Result<(), sqlx::Error> {
    let offer = s["metadata"]["offer"].as_str().unwrap_or("unknown");
    let email = s["customer_details"]["email"].as_str().unwrap_or("");
    let mode = s["mode"].as_str().unwrap_or("payment");
    if let Some(cust) = s["customer"].as_str() {
        sqlx::query("INSERT INTO customers (stripe_customer_id,email,offer_code,mode) VALUES ($1,$2,$3,$4)
                     ON CONFLICT (stripe_customer_id) DO UPDATE SET offer_code=EXCLUDED.offer_code, email=EXCLUDED.email")
            .bind(cust).bind(email).bind(offer).bind(mode).execute(&app.db).await?;
        // back-fill attribution for a charge that arrived before this event
        sqlx::query("UPDATE revenue_events SET offer_code=$1, email=COALESCE(NULLIF(email,''),$2) WHERE customer_id=$3 AND offer_code IS NULL")
            .bind(offer).bind(email).bind(cust).execute(&app.db).await?;
    }
    event("checkout_completed", &[("offer", offer.to_string()), ("mode", mode.to_string())]);
    slack(app, format!(":tada: New SoloDept sale: {offer} ({mode})")).await;
    Ok(())
}

async fn on_charge(app: &App, c: &Value) -> Result<(), sqlx::Error> {
    if c["paid"].as_bool() == Some(false) {
        return Ok(());
    }
    let charge_id = c["id"].as_str().unwrap_or_default();
    let amount = c["amount"].as_i64().unwrap_or(0);
    let currency = c["currency"].as_str().unwrap_or("gbp");
    let customer = c["customer"].as_str();
    let email = c["billing_details"]["email"].as_str().or(c["receipt_email"].as_str()).unwrap_or("");
    let mut offer = c["metadata"]["offer"].as_str().map(str::to_string);
    if offer.is_none() {
        if let Some(cu) = customer {
            offer = sqlx::query_scalar("SELECT offer_code FROM customers WHERE stripe_customer_id=$1").bind(cu).fetch_optional(&app.db).await?;
        }
    }
    let when = c["created"].as_i64().and_then(|t| chrono::DateTime::from_timestamp(t, 0)).unwrap_or_else(chrono::Utc::now);
    sqlx::query("INSERT INTO revenue_events (stripe_id,kind,offer_code,email,customer_id,amount_pence,currency,occurred_at)
                 VALUES ($1,'charge',$2,$3,$4,$5,$6,$7) ON CONFLICT (stripe_id) DO NOTHING")
        .bind(charge_id).bind(&offer).bind(email).bind(customer).bind(amount).bind(currency).bind(when)
        .execute(&app.db).await?;
    reconcile_charge(app, charge_id).await;
    event("revenue", &[("offer", offer.clone().unwrap_or_else(|| "unknown".into())), ("gross_pence", amount.to_string())]);
    Ok(())
}

async fn on_refund(app: &App, c: &Value) -> Result<(), sqlx::Error> {
    let charge_id = c["id"].as_str().unwrap_or_default();
    let refunded = c["amount_refunded"].as_i64().unwrap_or(0);
    let offer: Option<String> = sqlx::query_scalar("SELECT offer_code FROM revenue_events WHERE stripe_id=$1").bind(charge_id).fetch_optional(&app.db).await?.flatten();
    // one cumulative refund row per charge, so partial refunds never double count
    sqlx::query("INSERT INTO revenue_events (stripe_id,kind,offer_code,email,amount_pence,fee_pence)
                 VALUES ($1,'refund',$2,$3,$4,0)
                 ON CONFLICT (stripe_id) DO UPDATE SET amount_pence = EXCLUDED.amount_pence, occurred_at = now()")
        .bind(format!("refund:{charge_id}")).bind(&offer).bind(c["billing_details"]["email"].as_str().unwrap_or("")).bind(refunded)
        .execute(&app.db).await?;
    event("refund", &[("refunded_pence", refunded.to_string())]);
    slack(app, format!(":warning: Refund recorded on {charge_id}: {}", revenue::gbp(refunded))).await;
    Ok(())
}

async fn reconcile_charge(app: &App, charge_id: &str) {
    match app.stripe.charge_fee(charge_id).await {
        Ok(Some((bt, fee))) => {
            let _ = sqlx::query("UPDATE revenue_events SET fee_pence=$1, balance_txn=$2 WHERE stripe_id=$3")
                .bind(fee).bind(bt).bind(charge_id).execute(&app.db).await;
        }
        Ok(None) => {}
        Err(e) => eprintln!("fee lookup failed for {charge_id}: {e}"),
    }
}

// ---------- auth ----------

async fn login_page(State(app): State<App>) -> Response {
    page(views::login(None, app.cfg.admin_token.is_some()))
}

#[derive(Deserialize)]
struct LoginForm { token: String }

async fn login(State(app): State<App>, Form(f): Form<LoginForm>) -> Response {
    let Some(t) = &app.cfg.admin_token else { return page(views::login(None, false)) };
    if f.token.as_bytes().ct_eq(t.as_bytes()).into() {
        let cookie = format!("sd_admin={}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=2592000", token_cookie_value(t));
        ([(header::SET_COOKIE, cookie)], Redirect::to("/hq")).into_response()
    } else {
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
        page(views::login(Some("That token isn't right."), true))
    }
}

async fn logout() -> Response {
    ([(header::SET_COOKIE, "sd_admin=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax".to_string())], Redirect::to("/")).into_response()
}

// ---------- ledger ----------

async fn ledger(app: &App, days: i64) -> Result<NetSummary, sqlx::Error> {
    let r = sqlx::query(
        "SELECT
           COALESCE(SUM(amount_pence) FILTER (WHERE kind='charge'),0)::BIGINT AS gross,
           COALESCE(SUM(fee_pence)    FILTER (WHERE kind='charge'),0)::BIGINT AS fees,
           COALESCE(SUM(amount_pence) FILTER (WHERE kind='refund'),0)::BIGINT AS refunds
         FROM revenue_events WHERE occurred_at >= now() - make_interval(days => $1::INT)",
    )
    .bind(days as i32).fetch_one(&app.db).await?;
    let model: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(cost_pence),0)::BIGINT FROM runs WHERE created_at >= now() - make_interval(days => $1::INT)")
        .bind(days as i32).fetch_one(&app.db).await?;
    let other: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(amount_pence),0)::BIGINT FROM expenses WHERE spent_on > CURRENT_DATE - $1::INT")
        .bind(days as i32).fetch_one(&app.db).await?;
    Ok(summarise(
        Ledger {
            gross: r.get("gross"),
            stripe_fees: r.get("fees"),
            refunds: r.get("refunds"),
            model_spend: model,
            hosting: prorate_hosting(app.cfg.hosting_month_pence, days),
            other_expenses: other,
        },
        app.cfg.vat_registered,
    ))
}

#[derive(Deserialize)]
struct DaysQ { days: Option<i64>, msg: Option<String> }

fn clamp_days(d: Option<i64>) -> i64 { d.unwrap_or(30).clamp(1, 366) }

async fn revenue_page(State(app): State<App>, headers: HeaderMap, Query(q): Query<DaysQ>) -> HtmlResult {
    require_admin(&app, &headers)?;
    let days = clamp_days(q.days);
    let s = ledger(&app, days).await.map_err(err500)?;
    let rows = sqlx::query(
        "SELECT occurred_at, kind, COALESCE(offer_code,'unattributed') AS offer, COALESCE(email,'') AS email, amount_pence, fee_pence
         FROM revenue_events WHERE occurred_at >= now() - make_interval(days => $1::INT) ORDER BY occurred_at DESC LIMIT 200")
        .bind(days as i32).fetch_all(&app.db).await.map_err(err500)?
        .into_iter()
        .map(|r| views::RevRow { at: fmt_time(r.get("occurred_at")), kind: r.get("kind"), offer: r.get("offer"), email: r.get("email"), amount: r.get("amount_pence"), fee: r.get("fee_pence") })
        .collect::<Vec<_>>();
    let unrec: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM revenue_events WHERE kind='charge' AND fee_pence IS NULL").fetch_one(&app.db).await.map_err(err500)?;
    let flash = match q.msg.as_deref() { Some("reconciled") => Some("Fees fetched from Stripe."), Some("expense") => Some("Expense saved."), _ => None };
    Ok(page(views::revenue(days, &s, &rows, unrec, app.cfg.vat_registered, app.cfg.hosting_month_pence, flash)))
}

async fn reconcile(State(app): State<App>, headers: HeaderMap) -> HtmlResult {
    require_admin(&app, &headers)?;
    let ids: Vec<String> = sqlx::query_scalar("SELECT stripe_id FROM revenue_events WHERE kind='charge' AND fee_pence IS NULL LIMIT 100")
        .fetch_all(&app.db).await.map_err(err500)?;
    for id in ids { reconcile_charge(&app, &id).await; }
    Ok(Redirect::to("/hq/revenue?msg=reconciled").into_response())
}

#[derive(Deserialize)]
struct ExpenseForm { label: String, amount: String, spent_on: Option<String> }

async fn add_expense(State(app): State<App>, headers: HeaderMap, Form(f): Form<ExpenseForm>) -> HtmlResult {
    require_admin(&app, &headers)?;
    let pence = f.amount.trim().parse::<f64>().ok().filter(|v| *v >= 0.0 && *v < 1e7).map(|v| (v * 100.0).round() as i64)
        .ok_or_else(|| (StatusCode::BAD_REQUEST, "Amount must be a number like 12.50").into_response())?;
    let date = f.spent_on.as_deref().and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).unwrap_or_else(|| chrono::Utc::now().date_naive());
    sqlx::query("INSERT INTO expenses (label, amount_pence, spent_on) VALUES ($1,$2,$3)")
        .bind(f.label.trim()).bind(pence).bind(date).execute(&app.db).await.map_err(err500)?;
    Ok(Redirect::to("/hq/revenue?msg=expense").into_response())
}

async fn api_revenue(State(app): State<App>, headers: HeaderMap, Query(q): Query<DaysQ>) -> Response {
    if !bearer_ok(&app, &headers) { return (StatusCode::UNAUTHORIZED, "missing or wrong bearer token").into_response(); }
    let days = clamp_days(q.days);
    match ledger(&app, days).await {
        Ok(s) => Json(json!({ "app": "solodept-hq", "days": days, "currency": "GBP", "unit": "pence", "summary": s })).into_response(),
        Err(e) => err500(e),
    }
}

// ---------- departments, runs, memory ----------

struct Dept { id: i64, slug: String, level: i32, cap: i64, name: String }

async fn dept_by_slug(app: &App, slug: &str) -> Result<Option<Dept>, sqlx::Error> {
    Ok(sqlx::query("SELECT id, slug, level, daily_cap_pence, name FROM departments WHERE slug=$1")
        .bind(slug).fetch_optional(&app.db).await?
        .map(|r| Dept { id: r.get("id"), slug: r.get("slug"), level: r.get("level"), cap: r.get("daily_cap_pence"), name: r.get("name") }))
}

async fn hq_home(State(app): State<App>, headers: HeaderMap) -> HtmlResult {
    require_admin(&app, &headers)?;
    let cards = sqlx::query(
        "SELECT d.slug, d.name, d.mission, d.level, d.streak, d.daily_cap_pence, d.from_video,
           (SELECT COUNT(*) FROM runs r WHERE r.department_id=d.id AND r.created_at >= now() - interval '7 days') AS runs7,
           (SELECT COALESCE(SUM(cost_pence),0)::BIGINT FROM runs r WHERE r.department_id=d.id AND r.created_at >= date_trunc('day', now())) AS spend,
           (SELECT COUNT(*) FROM runs r WHERE r.department_id=d.id AND r.status='pending_approval') AS pending
         FROM departments d ORDER BY d.from_video DESC, d.id")
        .fetch_all(&app.db).await.map_err(err500)?
        .into_iter()
        .map(|r| views::DeptCard {
            slug: r.get("slug"), name: r.get("name"), mission: r.get("mission"), level: r.get("level"), streak: r.get("streak"),
            runs_7d: r.get("runs7"), spend_today: r.get("spend"), cap: r.get("daily_cap_pence"), pending: r.get("pending"), from_video: r.get("from_video"),
        })
        .collect::<Vec<_>>();
    let s30 = ledger(&app, 30).await.map_err(err500)?;
    let pending: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM runs WHERE status='pending_approval'").fetch_one(&app.db).await.map_err(err500)?;
    let wl: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM waitlist").fetch_one(&app.db).await.map_err(err500)?;
    Ok(page(views::hq_home(&cards, &s30, pending, wl, app.stripe.configured(), app.stripe.is_test_mode())))
}

fn to_run_row(r: &sqlx::postgres::PgRow) -> views::RunRow {
    views::RunRow {
        id: r.get("id"), dept_slug: r.get("slug"), summary: r.get("summary"), output: r.get("output"), kind: r.get("kind"),
        tier: r.get("model_tier"), tokens: r.get("tokens"), cost: r.get("cost_pence"), status: r.get("status"),
        verdict: r.get("verdict"), at: fmt_time(r.get("created_at")),
    }
}

const RUN_COLS: &str = "r.id, d.slug, r.summary, r.output, r.kind, r.model_tier, r.tokens, r.cost_pence, r.status, r.verdict, r.created_at";

#[derive(Deserialize)]
struct MsgQ { msg: Option<String> }

async fn dept_page(State(app): State<App>, headers: HeaderMap, Path(slug): Path<String>, Query(q): Query<MsgQ>) -> HtmlResult {
    require_admin(&app, &headers)?;
    let Some(r) = sqlx::query("SELECT * FROM departments WHERE slug=$1").bind(&slug).fetch_optional(&app.db).await.map_err(err500)? else {
        return Err((StatusCode::NOT_FOUND, "No such department").into_response());
    };
    let d = views::DeptPage {
        slug: r.get("slug"), name: r.get("name"), mission: r.get("mission"), tasks: r.get("tasks"), data_sources: r.get("data_sources"),
        tools: r.get("tools"), guardrails: r.get("guardrails"), schedule: r.get("schedule"), metric: r.get("metric"),
        level: r.get("level"), streak: r.get("streak"), cap: r.get("daily_cap_pence"),
    };
    let id: i64 = r.get("id");
    let runs = sqlx::query(&format!("SELECT {RUN_COLS} FROM runs r JOIN departments d ON d.id=r.department_id WHERE r.department_id=$1 ORDER BY r.created_at DESC LIMIT 50"))
        .bind(id).fetch_all(&app.db).await.map_err(err500)?.iter().map(to_run_row).collect::<Vec<_>>();
    let mem = sqlx::query("SELECT kind, body, created_at FROM memory WHERE department_id=$1 ORDER BY created_at DESC LIMIT 20")
        .bind(id).fetch_all(&app.db).await.map_err(err500)?
        .into_iter().map(|m| views::Mem { kind: m.get("kind"), body: m.get("body"), at: fmt_time(m.get("created_at")) }).collect::<Vec<_>>();
    let flash = match q.msg.as_deref() {
        Some("run") => Some("Run logged."),
        Some("cap") => Some("Not logged: this department has reached its daily spend cap."),
        Some("fact") => Some("Fact saved to memory."),
        _ => None,
    };
    Ok(page(views::dept_page(&d, &runs, &mem, flash)))
}

struct NewRun { summary: String, output: String, kind: RunKind, tier: ModelTier, tokens: i64 }

enum CreateErr { Cap, Db(sqlx::Error) }

async fn create_run(app: &App, d: &Dept, nr: NewRun) -> Result<(i64, String, i64), CreateErr> {
    let cost = app.cfg.pricing.run_cost_pence(nr.tier, nr.tokens);
    let spent: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(cost_pence),0)::BIGINT FROM runs WHERE department_id=$1 AND created_at >= date_trunc('day', now())")
        .bind(d.id).fetch_one(&app.db).await.map_err(CreateErr::Db)?;
    if spent + cost > d.cap {
        event("spend_cap_hit", &[("dept", d.slug.clone())]);
        slack(app, format!(":no_entry: #{} hit its daily spend cap ({})", d.slug, revenue::gbp(d.cap))).await;
        return Err(CreateErr::Cap);
    }
    let level = AutonomyLevel::from_i32(d.level);
    let status = if needs_approval(level, nr.kind) { "pending_approval" } else { "done" };
    let summary: String = nr.summary.chars().take(300).collect();
    let id: i64 = sqlx::query_scalar("INSERT INTO runs (department_id, summary, output, kind, model_tier, tokens, cost_pence, status) VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id")
        .bind(d.id).bind(&summary).bind(&nr.output).bind(nr.kind.as_str()).bind(nr.tier.as_str()).bind(nr.tokens.max(0)).bind(cost).bind(status)
        .fetch_one(&app.db).await.map_err(CreateErr::Db)?;
    sqlx::query("INSERT INTO memory (department_id, kind, body, source_run_id) VALUES ($1,'logbook',$2,$3)")
        .bind(d.id).bind(format!("Run #{id} ({}): {summary}", nr.kind.as_str())).bind(id).execute(&app.db).await.map_err(CreateErr::Db)?;
    event("run", &[("dept", d.slug.clone()), ("status", status.into()), ("cost_pence", cost.to_string())]);
    if status == "pending_approval" {
        slack(app, format!(":raised_hand: #{} ({}) needs approval for run #{id}: {summary}", d.slug, d.name)).await;
    }
    Ok((id, status.to_string(), cost))
}

#[derive(Deserialize)]
struct RunForm { summary: String, output: Option<String>, kind: Option<String>, model_tier: Option<String>, tokens: Option<i64> }

async fn log_run_form(State(app): State<App>, headers: HeaderMap, Path(slug): Path<String>, Form(f): Form<RunForm>) -> HtmlResult {
    require_admin(&app, &headers)?;
    let d = dept_by_slug(&app, &slug).await.map_err(err500)?.ok_or_else(|| (StatusCode::NOT_FOUND, "No such department").into_response())?;
    let nr = NewRun { summary: f.summary, output: f.output.unwrap_or_default(), kind: RunKind::parse(f.kind.as_deref().unwrap_or("")),
        tier: ModelTier::parse(f.model_tier.as_deref().unwrap_or("")), tokens: f.tokens.unwrap_or(0) };
    match create_run(&app, &d, nr).await {
        Ok(_) => Ok(Redirect::to(&format!("/hq/dept/{slug}?msg=run")).into_response()),
        Err(CreateErr::Cap) => Ok(Redirect::to(&format!("/hq/dept/{slug}?msg=cap")).into_response()),
        Err(CreateErr::Db(e)) => Err(err500(e)),
    }
}

#[derive(Deserialize)]
struct FactForm { body: String }

async fn add_fact(State(app): State<App>, headers: HeaderMap, Path(slug): Path<String>, Form(f): Form<FactForm>) -> HtmlResult {
    require_admin(&app, &headers)?;
    let d = dept_by_slug(&app, &slug).await.map_err(err500)?.ok_or_else(|| (StatusCode::NOT_FOUND, "No such department").into_response())?;
    let body: String = f.body.trim().chars().take(2000).collect();
    if !body.is_empty() {
        sqlx::query("INSERT INTO memory (department_id, kind, body) VALUES ($1,'fact',$2)").bind(d.id).bind(body).execute(&app.db).await.map_err(err500)?;
    }
    Ok(Redirect::to(&format!("/hq/dept/{slug}?msg=fact")).into_response())
}

async fn run_row_html(app: &App, id: i64) -> HtmlResult {
    let r = sqlx::query(&format!("SELECT {RUN_COLS} FROM runs r JOIN departments d ON d.id=r.department_id WHERE r.id=$1"))
        .bind(id).fetch_optional(&app.db).await.map_err(err500)?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "No such run").into_response())?;
    Ok(Html(views::run_row(&to_run_row(&r)).into_string()).into_response())
}

#[derive(Deserialize)]
struct FeedbackForm { verdict: String, why: Option<String> }

/// Feedback is how departments earn autonomy: passable runs build a streak toward promotion,
/// a miss resets it, and every "why" becomes a lesson in memory.
async fn feedback(State(app): State<App>, headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<FeedbackForm>) -> HtmlResult {
    require_admin(&app, &headers)?;
    let passable = f.verdict == "passable";
    let mut tx = app.db.begin().await.map_err(err500)?;
    let row = sqlx::query("UPDATE runs SET verdict=$1 WHERE id=$2 AND verdict IS NULL RETURNING department_id")
        .bind(if passable { "passable" } else { "not_passable" }).bind(id).fetch_optional(&mut *tx).await.map_err(err500)?;
    let Some(row) = row else { tx.rollback().await.ok(); return run_row_html(&app, id).await };
    let dept_id: i64 = row.get("department_id");
    let why = f.why.unwrap_or_default().trim().chars().take(1000).collect::<String>();
    if !why.is_empty() {
        let body = if passable { format!("Keep doing (run #{id}): {why}") } else { format!("Avoid (run #{id}): {why}") };
        sqlx::query("INSERT INTO memory (department_id, kind, body, source_run_id) VALUES ($1,'lesson',$2,$3)")
            .bind(dept_id).bind(body).bind(id).execute(&mut *tx).await.map_err(err500)?;
    }
    let d = sqlx::query("SELECT slug, level, streak FROM departments WHERE id=$1 FOR UPDATE").bind(dept_id).fetch_one(&mut *tx).await.map_err(err500)?;
    let slug: String = d.get("slug");
    let level = AutonomyLevel::from_i32(d.get("level"));
    let mut streak: i32 = d.get("streak");
    let mut new_level = level;
    if passable {
        streak += 1;
        if let Some(need) = level.promotion_streak() {
            if streak >= need { new_level = level.next(); streak = 0; }
        }
    } else {
        streak = 0;
    }
    sqlx::query("UPDATE departments SET level=$1, streak=$2 WHERE id=$3").bind(new_level as i32).bind(streak).bind(dept_id).execute(&mut *tx).await.map_err(err500)?;
    if new_level != level {
        sqlx::query("INSERT INTO memory (department_id, kind, body) VALUES ($1,'logbook',$2)")
            .bind(dept_id).bind(format!("Promoted from {} to {} after a streak of passable runs.", level.label(), new_level.label()))
            .execute(&mut *tx).await.map_err(err500)?;
    }
    tx.commit().await.map_err(err500)?;
    if new_level != level {
        event("autonomy_promoted", &[("dept", slug.clone()), ("level", (new_level as i32).to_string())]);
        slack(&app, format!(":arrow_up: #{slug} promoted to {}", new_level.label())).await;
    }
    run_row_html(&app, id).await
}

async fn set_status(app: &App, headers: &HeaderMap, id: i64, status: &str) -> HtmlResult {
    require_admin(app, headers)?;
    sqlx::query("UPDATE runs SET status=$1 WHERE id=$2 AND status='pending_approval'").bind(status).bind(id).execute(&app.db).await.map_err(err500)?;
    event("approval", &[("run", id.to_string()), ("status", status.into())]);
    run_row_html(app, id).await
}

async fn approve(State(app): State<App>, headers: HeaderMap, Path(id): Path<i64>) -> HtmlResult { set_status(&app, &headers, id, "approved").await }
async fn reject(State(app): State<App>, headers: HeaderMap, Path(id): Path<i64>) -> HtmlResult { set_status(&app, &headers, id, "rejected").await }

async fn approvals(State(app): State<App>, headers: HeaderMap) -> HtmlResult {
    require_admin(&app, &headers)?;
    let rows = sqlx::query(&format!("SELECT {RUN_COLS} FROM runs r JOIN departments d ON d.id=r.department_id WHERE r.status='pending_approval' ORDER BY r.created_at"))
        .fetch_all(&app.db).await.map_err(err500)?.iter().map(to_run_row).collect::<Vec<_>>();
    Ok(page(views::approvals(&rows)))
}

async fn memory_export(State(app): State<App>, headers: HeaderMap, Path(file): Path<String>) -> HtmlResult {
    require_admin(&app, &headers)?;
    let slug = file.strip_suffix(".md").unwrap_or(&file).to_string();
    let d = dept_by_slug(&app, &slug).await.map_err(err500)?.ok_or_else(|| (StatusCode::NOT_FOUND, "No such department").into_response())?;
    let rows = sqlx::query("SELECT kind, body, created_at FROM memory WHERE department_id=$1 ORDER BY kind, created_at").bind(d.id).fetch_all(&app.db).await.map_err(err500)?;
    let mut md = format!("# {} memory\n\n", d.name);
    for (kind, title) in [("fact", "Facts"), ("lesson", "Lessons"), ("logbook", "Logbook")] {
        md.push_str(&format!("## {title}\n\n"));
        for r in rows.iter().filter(|r| r.get::<String, _>("kind") == kind) {
            md.push_str(&format!("- {} ({})\n", r.get::<String, _>("body"), fmt_time(r.get("created_at"))));
        }
        md.push('\n');
    }
    Ok(([(header::CONTENT_TYPE, "text/markdown; charset=utf-8"), (header::CONTENT_DISPOSITION, "inline")], md).into_response())
}

// ---------- agent API ----------

#[derive(Deserialize)]
struct ApiRun { department: String, summary: String, output: Option<String>, kind: Option<String>, model_tier: Option<String>, tokens: Option<i64> }

async fn api_create_run(State(app): State<App>, headers: HeaderMap, Json(b): Json<ApiRun>) -> Response {
    if !bearer_ok(&app, &headers) { return (StatusCode::UNAUTHORIZED, Json(json!({"error":"missing or wrong bearer token"}))).into_response(); }
    let d = match dept_by_slug(&app, &b.department).await {
        Ok(Some(d)) => d,
        Ok(None) => return (StatusCode::NOT_FOUND, Json(json!({"error":"unknown department"}))).into_response(),
        Err(e) => return err500(e),
    };
    let nr = NewRun { summary: b.summary, output: b.output.unwrap_or_default(), kind: RunKind::parse(b.kind.as_deref().unwrap_or("internal")),
        tier: ModelTier::parse(b.model_tier.as_deref().unwrap_or("cheap")), tokens: b.tokens.unwrap_or(0) };
    match create_run(&app, &d, nr).await {
        Ok((id, status, cost)) => (StatusCode::CREATED, Json(json!({
            "id": id, "status": status, "cost_pence": cost,
            "proceed": status == "done",
            "note": if status == "done" { "Run recorded; act on it." } else { "Wait: a human must approve this run in HQ before it takes effect." }
        }))).into_response(),
        Err(CreateErr::Cap) => (StatusCode::TOO_MANY_REQUESTS, Json(json!({"error":"daily spend cap reached for this department; stop for today"}))).into_response(),
        Err(CreateErr::Db(e)) => err500(e),
    }
}

#[derive(Deserialize)]
struct RecallQ { q: Option<String> }

/// Recall step before a task: all facts, plus the lessons and logbook entries most relevant to `q`.
async fn api_memory(State(app): State<App>, headers: HeaderMap, Path(slug): Path<String>, Query(q): Query<RecallQ>) -> Response {
    if !bearer_ok(&app, &headers) { return (StatusCode::UNAUTHORIZED, "missing or wrong bearer token").into_response(); }
    let d = match dept_by_slug(&app, &slug).await { Ok(Some(d)) => d, Ok(None) => return (StatusCode::NOT_FOUND, "unknown department").into_response(), Err(e) => return err500(e) };
    let facts: Vec<String> = match sqlx::query_scalar("SELECT body FROM memory WHERE department_id=$1 AND kind='fact' ORDER BY created_at").bind(d.id).fetch_all(&app.db).await {
        Ok(v) => v, Err(e) => return err500(e),
    };
    let query = q.q.unwrap_or_default();
    let related = if query.trim().is_empty() {
        sqlx::query("SELECT kind, body FROM memory WHERE department_id=$1 AND kind IN ('lesson','logbook') ORDER BY (kind='lesson') DESC, created_at DESC LIMIT 15")
            .bind(d.id).fetch_all(&app.db).await
    } else {
        sqlx::query("SELECT kind, body FROM memory WHERE department_id=$1 AND kind IN ('lesson','logbook') AND tsv @@ plainto_tsquery('english',$2)
                     ORDER BY ts_rank(tsv, plainto_tsquery('english',$2)) DESC, (kind='lesson') DESC LIMIT 15")
            .bind(d.id).bind(&query).fetch_all(&app.db).await
    };
    let related = match related { Ok(v) => v, Err(e) => return err500(e) };
    let level = AutonomyLevel::from_i32(d.level);
    Json(json!({
        "department": d.slug,
        "autonomy": level.label(),
        "facts": facts,
        "relevant": related.iter().map(|r| json!({"kind": r.get::<String,_>("kind"), "body": r.get::<String,_>("body")})).collect::<Vec<_>>(),
        "rules": ["Publishing and spending always need human approval.", "Stop if POST /api/runs returns 429 (spend cap)."]
    })).into_response()
}

// ---------- marketing ----------

async fn marketing(State(app): State<App>, headers: HeaderMap) -> HtmlResult {
    require_admin(&app, &headers)?;
    let wl = sqlx::query("SELECT email, interest, created_at FROM waitlist ORDER BY created_at DESC LIMIT 50")
        .fetch_all(&app.db).await.map_err(err500)?
        .into_iter().map(|r| views::WaitRow { email: r.get("email"), interest: r.get("interest"), at: fmt_time(r.get("created_at")) }).collect::<Vec<_>>();
    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM waitlist").fetch_one(&app.db).await.map_err(err500)?;
    let mut counts = vec![];
    for o in domain::OFFERS {
        let r = sqlx::query("SELECT COUNT(*) AS n, COALESCE(SUM(amount_pence),0)::BIGINT AS g FROM revenue_events WHERE kind='charge' AND offer_code=$1 AND occurred_at >= now() - interval '30 days'")
            .bind(o.code).fetch_one(&app.db).await.map_err(err500)?;
        counts.push((o.name.to_string(), r.get::<i64, _>("n"), r.get::<i64, _>("g")));
    }
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, pulldown_cmark::Parser::new_ext(include_str!("../MARKETING.md"), pulldown_cmark::Options::ENABLE_TABLES));
    Ok(page(views::marketing(&html, &wl, total, &counts)))
}
