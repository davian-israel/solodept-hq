use crate::domain::{AutonomyLevel, OFFERS};
use crate::revenue::{gbp, NetSummary};
use maud::{html, Markup, PreEscaped, DOCTYPE};

const CSS: &str = r#"
:root{--primary:#a03b00;--violet:#7b40e0;--bg:#fff8f6;--s0:#fff;--s1:#fbf2ef;--s2:#f5ece9;--fg:#1e1b19;--fg2:#594138;--mut:#7a5f55;
--b:rgba(0,0,0,.08);--bs:rgba(0,0,0,.15);--green:#0f8a5f;--blue:#2563eb;--amber:#b45309;--red:#c0392b;
--hf:'Space Grotesk',system-ui,sans-serif;--bf:'Plus Jakarta Sans',system-ui,sans-serif;--mono:ui-monospace,Menlo,monospace}
@media (prefers-color-scheme:dark){:root{--bg:#060B18;--s0:#101D35;--s1:#0B1426;--s2:#162544;--fg:#F8FAFC;--fg2:#CBD5E1;--mut:#94A3B8;
--b:rgba(255,255,255,.08);--bs:rgba(255,255,255,.16);--primary:#FF6B35;--violet:#b794ff;--green:#34d399;--blue:#60a5fa;--amber:#fbbf24;--red:#f87171}}
@media (prefers-reduced-motion:reduce){*{transition:none!important;animation:none!important}}
*{box-sizing:border-box;min-width:0}body{margin:0;background:var(--bg);color:var(--fg);font:16px/1.6 var(--bf);overflow-x:clip}
h1,h2,h3{font-family:var(--hf);letter-spacing:-.02em;margin:0 0 8px;text-wrap:balance}a{color:var(--primary)}
:focus-visible{outline:3px solid var(--primary);outline-offset:2px;border-radius:6px}
.wrap{max-width:1160px;margin:0 auto;padding:0 20px 60px}
nav.top{display:flex;gap:6px;align-items:center;flex-wrap:wrap;padding:14px 0;border-bottom:1px solid var(--b);margin-bottom:22px}
nav.top .brand{font-family:var(--hf);font-weight:700;font-size:19px;margin-right:auto;text-decoration:none;color:var(--fg)}
nav.top a.l{text-decoration:none;color:var(--fg2);padding:8px 12px;border-radius:999px;font-size:15px}nav.top a.l:hover{background:var(--s2)}
.card{background:var(--s0);border:1px solid var(--b);border-radius:16px;padding:18px;box-shadow:0 4px 12px rgba(30,27,25,.06)}
.grid{display:grid;gap:14px}.g2{grid-template-columns:repeat(2,minmax(0,1fr))}.g3{grid-template-columns:repeat(3,minmax(0,1fr))}.g4{grid-template-columns:repeat(4,minmax(0,1fr))}
@media(max-width:860px){.g2,.g3,.g4{grid-template-columns:1fr}}
.kpi b{display:block;font-family:var(--hf);font-size:clamp(24px,3.4vw,34px);line-height:1.1}.kpi span{font-size:13.5px;color:var(--mut)}
.btn{display:inline-flex;align-items:center;justify-content:center;gap:6px;border:1px solid var(--bs);background:var(--s0);color:var(--fg);border-radius:10px;padding:9px 14px;min-height:44px;font:inherit;font-size:15px;cursor:pointer;text-decoration:none}
.btn.p{background:var(--primary);border-color:var(--primary);color:#fff}.btn.ok{background:var(--green);border-color:var(--green);color:#fff}.btn.no{background:var(--red);border-color:var(--red);color:#fff}
input,textarea,select{font:inherit;font-size:16px;color:var(--fg);background:var(--s0);border:1px solid var(--bs);border-radius:10px;padding:9px 12px;min-height:44px;width:100%}
label{font-size:14px;color:var(--fg2);display:block;margin:8px 0 4px}
table{width:100%;border-collapse:collapse;font-size:14.5px}th,td{padding:8px 10px;border-bottom:1px solid var(--b);text-align:left;vertical-align:top}
th{font-size:13px;color:var(--mut);font-weight:600}td.n,th.n{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}
.scroll{overflow-x:auto}.mut{color:var(--mut)}.small{font-size:13.5px}
.pill{display:inline-block;font-size:12px;padding:2px 9px;border-radius:999px;background:var(--s2);color:var(--fg2);white-space:nowrap}
.l0{background:var(--red);color:#fff}.l1{background:var(--amber);color:#111}.l2{background:var(--blue);color:#fff}.l3{background:var(--green);color:#111}
.flash{padding:12px 14px;border-radius:12px;background:var(--s1);border:1px solid var(--bs);margin:12px 0}
.hero{padding:34px 0 20px}.hero h1{font-size:clamp(32px,5vw,52px);line-height:1.05}.hero p.deck{font-size:18px;color:var(--fg2);max-width:680px}
.offer h3{font-size:19px}.offer .price{font-family:var(--hf);font-size:30px;font-weight:700}.offer p{font-size:14.5px;color:var(--fg2)}
.dept{display:flex;flex-direction:column;gap:6px;text-decoration:none;color:inherit}.dept:hover{border-color:var(--primary)}
.row{display:flex;gap:8px;flex-wrap:wrap;align-items:center}.bar{height:10px;background:var(--s2);border-radius:5px;overflow:hidden}.bar i{display:block;height:100%;background:var(--primary)}
pre{white-space:pre-wrap;font-family:var(--mono);font-size:13px;background:var(--s1);padding:12px;border-radius:10px}
footer{margin-top:40px;font-size:13px;color:var(--mut)}
"#;

pub fn layout(title: &str, admin: bool, body: Markup) -> Markup {
    html! {
        (DOCTYPE)
        html lang="en-GB" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) " · SoloDept" }
                meta name="description" content="SoloDept runs AI agent departments for one-person companies: specs, memory, earned autonomy, human approvals and a net-revenue ledger.";
                link rel="preconnect" href="https://fonts.googleapis.com";
                link rel="preconnect" href="https://fonts.gstatic.com" crossorigin;
                link href="https://fonts.googleapis.com/css2?family=Space+Grotesk:wght@500;700&family=Plus+Jakarta+Sans:wght@400;600&display=swap" rel="stylesheet";
                style { (PreEscaped(CSS)) }
                script src="/static/htmx-2.0.4.min.js" defer {}
            }
            body {
                div.wrap {
                    nav.top {
                        a.brand href=(if admin { "/hq" } else { "/" }) { "SoloDept" @if admin { " HQ" } }
                        @if admin {
                            a.l href="/hq" { "Departments" }
                            a.l href="/hq/approvals" { "Approvals" }
                            a.l href="/hq/revenue" { "Net revenue" }
                            a.l href="/hq/marketing" { "Marketing" }
                            form method="post" action="/logout" style="margin:0" { button.btn type="submit" { "Log out" } }
                        } @else {
                            a.l href="/#how" { "How it works" }
                            a.l href="/#pricing" { "Pricing" }
                            a.l href="/hq" { "HQ login" }
                        }
                    }
                    (body)
                    footer {
                        "SoloDept · built in the UK by Davian Robinson · "
                        a href="/privacy" { "Privacy" }
                    }
                }
            }
        }
    }
}

pub fn landing(stripe_ready: bool, test_mode: bool, flash: Option<&str>) -> Markup {
    layout("Run your company like three people with ten departments", false, html! {
        @if let Some(f) = flash { div.flash role="status" { (f) } }
        section.hero {
            h1 { "Run your company like three people with ten departments." }
            p.deck { "SoloDept gives a one-person company AI agent departments (support, creative, SEO, marketing, LLM Ops and more) that live in Slack, remember what they learn, and earn autonomy through your feedback. Anything that publishes or spends money still waits for you." }
            div.row { a.btn.p href="#pricing" { "See pricing" } a.btn href="#waitlist" { "Join the waitlist" } }
        }
        section id="how" {
            h2 { "How it works" }
            div.grid.g4 {
                div.card { h3 { "1 · Departments" } p.small { "Each department has a written spec: mission, tasks, data sources, tools, guardrails, schedule and success metric." } }
                div.card { h3 { "2 · Memory" } p.small { "Facts load on every run, a logbook records what happened, and lessons capture your feedback, so work compounds instead of starting fresh." } }
                div.card { h3 { "3 · Earned autonomy" } p.small { "Departments start in shadow mode. Six passable runs in a row unlock the next level, and any miss resets the streak." } }
                div.card { h3 { "4 · Net revenue" } p.small { "Stripe receipts minus fees, refunds, VAT, model spend and hosting, so you see the profit, not just the gross." } }
            }
            p.mut.small { "I built SoloDept to run my own portfolio of small UK web apps. It's new: there are no customer testimonials yet, and I won't invent any." }
        }
        section id="pricing" style="margin-top:30px" {
            h2 { "Pricing" }
            p.mut.small { "Prices include VAT where applicable. Hosted plans are monthly and you can cancel any time." @if stripe_ready && test_mode { " Payments are in Stripe test mode: no real money is taken." } }
            div.grid.g4 {
                @for o in OFFERS {
                    div.card.offer {
                        h3 { (o.name) }
                        div.price { (gbp(o.pence)) @if o.recurring { span.mut style="font-size:15px" { "/month" } } }
                        p { (o.blurb) }
                        p.mut.small { "For: " (o.audience) }
                        @if stripe_ready {
                            form method="post" action={ "/checkout/" (o.code) } { button.btn.p type="submit" { "Buy " (o.name) } }
                        } @else {
                            a.btn href="#waitlist" { "Join the waitlist" }
                        }
                    }
                }
            }
        }
        section id="waitlist" style="margin-top:30px" {
            div.card style="max-width:620px" {
                h2 { "Get the build notes" }
                p.mut.small { "Weekly notes on running a portfolio with agent departments, plus early access. Unsubscribe any time." }
                form hx-post="/waitlist" hx-target="this" hx-swap="outerHTML" method="post" action="/waitlist" {
                    label for="email" { "Email" }
                    input id="email" type="email" name="email" required autocomplete="email";
                    label for="interest" { "What would you hand to a department first? (optional)" }
                    input id="interest" type="text" name="interest" maxlength="200";
                    label style="display:flex;gap:8px;align-items:flex-start" {
                        input type="checkbox" name="consent" value="yes" required style="width:auto;min-height:auto;margin-top:5px";
                        span { "I agree to receive SoloDept emails. See the " a href="/privacy" { "privacy notice" } "." }
                    }
                    button.btn.p type="submit" style="margin-top:10px" { "Join" }
                }
            }
        }
    })
}

pub fn privacy() -> Markup {
    layout("Privacy", false, html! {
        h1 { "Privacy notice" }
        p { "SoloDept is run by Davian Robinson in the UK. If you join the waitlist we store your email address and your optional note, so we can send build notes and early access. Lawful basis: consent. You can unsubscribe or ask for deletion at any time by replying to any email." }
        p { "Payments are handled by Stripe. We receive your email, the product you bought and Stripe's fee and payout records, and use them for accounting. We never see your card details." }
        p { "Data is hosted on Railway. We don't sell data or use it for advertising." }
    })
}

pub fn thanks() -> Markup {
    layout("Thank you", false, html! {
        h1 { "Thank you, payment received" }
        p { "You'll get a Stripe receipt by email. I'll be in touch within one working day with next steps for your plan." }
        a.btn href="/" { "Back to SoloDept" }
    })
}

pub fn login(msg: Option<&str>, token_set: bool) -> Markup {
    layout("HQ login", false, html! {
        div.card style="max-width:480px" {
            h1 { "SoloDept HQ" }
            @if !token_set {
                p { "HQ is locked until the " code { "ADMIN_TOKEN" } " variable is set on the Railway service." }
            } @else {
                @if let Some(m) = msg { div.flash role="alert" { (m) } }
                form method="post" action="/login" {
                    label for="token" { "Admin token" }
                    input id="token" type="password" name="token" required autocomplete="current-password";
                    button.btn.p type="submit" style="margin-top:10px" { "Enter HQ" }
                }
            }
        }
    })
}

pub struct DeptCard {
    pub slug: String,
    pub name: String,
    pub mission: String,
    pub level: i32,
    pub streak: i32,
    pub runs_7d: i64,
    pub spend_today: i64,
    pub cap: i64,
    pub pending: i64,
    pub from_video: bool,
}

pub fn streak_bar(level: AutonomyLevel, streak: i32) -> Markup {
    html! {
        @if let Some(need) = level.promotion_streak() {
            div.bar title={ (streak) " of " (need) " passable runs to the next level" } { i style={ "width:" ((streak * 100 / need).min(100)) "%" } {} }
            div.mut.small { (streak) "/" (need) " passable in a row → " (level.next().label()) }
        } @else {
            div.mut.small { "Top level reached" }
        }
    }
}

pub fn hq_home(cards: &[DeptCard], s30: &NetSummary, pending: i64, waitlist: i64, stripe_ready: bool, test_mode: bool) -> Markup {
    layout("Departments", true, html! {
        @if !stripe_ready { div.flash { "Stripe isn't connected yet. Set " code { "STRIPE_SECRET_KEY" } " and " code { "STRIPE_WEBHOOK_SECRET" } " on the Railway service to take payments." } }
        @else if test_mode { div.flash { "Stripe is in test mode." } }
        div.grid.g4 {
            div.card.kpi { b { (gbp(s30.net_revenue)) } span { "Net revenue, 30 days (after Stripe fees and refunds)" } }
            div.card.kpi { b { (gbp(s30.net_profit)) } span { "Net profit, 30 days (after VAT, models, hosting, expenses)" } }
            a.card.kpi href="/hq/approvals" style="text-decoration:none;color:inherit" { b { (pending) } span { "Runs waiting for your approval" } }
            a.card.kpi href="/hq/marketing" style="text-decoration:none;color:inherit" { b { (waitlist) } span { "Waitlist emails (owned channel)" } }
        }
        h2 style="margin-top:28px" { "Departments" }
        div.grid.g3 {
            @for c in cards {
                @let lvl = AutonomyLevel::from_i32(c.level);
                a.card.dept href={ "/hq/dept/" (c.slug) } title=(c.name) {
                    div.row { strong { "#" (c.slug) } span.pill.(lvl.css()) { (lvl.label()) } @if c.pending > 0 { span.pill { (c.pending) " to approve" } } }
                    span.small.mut { (c.mission) }
                    (streak_bar(lvl, c.streak))
                    span.small { (c.runs_7d) " runs in 7 days · " (gbp(c.spend_today)) " of " (gbp(c.cap)) " daily cap" @if !c.from_video { " · SoloDept addition" } }
                }
            }
        }
    })
}

pub struct RunRow {
    pub id: i64,
    pub dept_slug: String,
    pub summary: String,
    pub output: String,
    pub kind: String,
    pub tier: String,
    pub tokens: i64,
    pub cost: i64,
    pub status: String,
    pub verdict: Option<String>,
    pub at: String,
}

pub fn run_row(r: &RunRow) -> Markup {
    html! {
        tr id={ "run-" (r.id) } {
            td { "#" (r.id) br; span.mut.small { (r.at) } }
            td { strong { (r.summary) } @if !r.output.is_empty() { details { summary.small { "Output" } pre { (r.output) } } } }
            td { span.pill { (r.kind) } " " span.pill { (r.tier) } }
            td.n { (gbp(r.cost)) br; span.mut.small { (r.tokens) " tok" } }
            td {
                @match r.status.as_str() {
                    "pending_approval" => {
                        div.row {
                            button.btn.ok hx-post={ "/hq/runs/" (r.id) "/approve" } hx-target={ "#run-" (r.id) } hx-swap="outerHTML" { "Approve" }
                            button.btn.no hx-post={ "/hq/runs/" (r.id) "/reject" } hx-target={ "#run-" (r.id) } hx-swap="outerHTML" { "Reject" }
                        }
                    }
                    s => { span.pill { (s.replace('_', " ")) } }
                }
            }
            td {
                @if let Some(v) = &r.verdict {
                    span.pill.(if v == "passable" { "l3" } else { "l0" }) { (v.replace('_', " ")) }
                } @else {
                    form hx-post={ "/hq/runs/" (r.id) "/feedback" } hx-target={ "#run-" (r.id) } hx-swap="outerHTML" {
                        label.small for={ "why-" (r.id) } { "Why? (becomes a lesson)" }
                        textarea id={ "why-" (r.id) } name="why" rows="2" maxlength="1000" {}
                        div.row style="margin-top:6px" {
                            button.btn.ok name="verdict" value="passable" { "Passable" }
                            button.btn.no name="verdict" value="not_passable" { "Not passable" }
                        }
                    }
                }
            }
        }
    }
}

pub fn runs_table(rows: &[RunRow], show_dept: bool) -> Markup {
    html! {
        div.scroll { table {
            thead { tr { th { "Run" } th { @if show_dept { "Department · " } "Summary" } th { "Kind" } th.n { "Cost" } th { "Status" } th { "Feedback" } } }
            tbody {
                @for r in rows {
                    @if show_dept { tr { td colspan="6" style="border:0;padding-bottom:0" { a href={ "/hq/dept/" (r.dept_slug) } { "#" (r.dept_slug) } } } }
                    (run_row(r))
                }
                @if rows.is_empty() { tr { td.mut colspan="6" { "No runs yet." } } }
            }
        } }
    }
}

pub struct DeptPage {
    pub slug: String, pub name: String, pub mission: String, pub tasks: String, pub data_sources: String,
    pub tools: String, pub guardrails: String, pub schedule: String, pub metric: String,
    pub level: i32, pub streak: i32, pub cap: i64,
}

pub struct Mem { pub kind: String, pub body: String, pub at: String }

pub fn dept_page(d: &DeptPage, runs: &[RunRow], mem: &[Mem], flash: Option<&str>) -> Markup {
    let lvl = AutonomyLevel::from_i32(d.level);
    layout(&d.name, true, html! {
        @if let Some(f) = flash { div.flash role="status" { (f) } }
        div.row { h1 style="margin:0" { "#" (d.slug) } span.pill.(lvl.css()) { (lvl.label()) } }
        p.mut { (d.mission) }
        div.grid.g2 {
            div.card {
                h3 { "Spec" }
                table { tbody {
                    tr { th { "Tasks" } td { (d.tasks) } }
                    tr { th { "Data sources" } td { (d.data_sources) } }
                    tr { th { "Tools" } td { (d.tools) } }
                    tr { th { "Guardrails" } td { (d.guardrails) " · Publishing and spending always need you." } }
                    tr { th { "Schedule" } td { (d.schedule) } }
                    tr { th { "Success metric" } td { (d.metric) } }
                    tr { th { "Daily spend cap" } td { (gbp(d.cap)) } }
                } }
                (streak_bar(lvl, d.streak))
            }
            div.card {
                h3 { "Log a run" }
                p.mut.small { "Agents post runs through " code { "POST /api/runs" } ". You can also log one by hand." }
                form method="post" action={ "/hq/dept/" (d.slug) "/runs" } {
                    label for="summary" { "Summary" } input id="summary" name="summary" required maxlength="300";
                    label for="output" { "Output (optional)" } textarea id="output" name="output" rows="3" {}
                    div.grid.g3 {
                        div { label for="kind" { "Kind" } select id="kind" name="kind" { option value="internal" { "Internal" } option value="publish" { "Publish" } option value="spend" { "Spend" } } }
                        div { label for="tier" { "Model" } select id="tier" name="model_tier" { option value="cheap" { "Cheap" } option value="frontier" { "Frontier" } } }
                        div { label for="tokens" { "Tokens" } input id="tokens" type="number" name="tokens" min="0" value="30000"; }
                    }
                    button.btn.p type="submit" style="margin-top:10px" { "Log run" }
                }
            }
        }
        h2 style="margin-top:26px" { "Runs" }
        (runs_table(runs, false))
        h2 style="margin-top:26px" { "Memory" }
        div.grid.g2 {
            div.card {
                h3 { "Add a fact" }
                p.mut.small { "Facts are loaded on every run, for example brand voice, prices or who the customer is." }
                form method="post" action={ "/hq/dept/" (d.slug) "/facts" } {
                    textarea name="body" rows="3" required maxlength="2000" {}
                    button.btn type="submit" style="margin-top:8px" { "Save fact" }
                }
                p.small { a href={ "/hq/memory/" (d.slug) ".md" } { "Export memory as Markdown" } }
            }
            div.card {
                h3 { "Latest memory" }
                @for m in mem { p.small { span.pill { (m.kind) } " " (m.body) br; span.mut { (m.at) } } }
                @if mem.is_empty() { p.mut { "Nothing yet." } }
            }
        }
    })
}

pub fn approvals(rows: &[RunRow]) -> Markup {
    layout("Approvals", true, html! {
        h1 { "Waiting for approval" }
        p.mut { "Every run that publishes or spends money lands here, along with internal runs from departments below L2." }
        (runs_table(rows, true))
    })
}

pub struct RevRow { pub at: String, pub kind: String, pub offer: String, pub email: String, pub amount: i64, pub fee: Option<i64> }

pub fn revenue(days: i64, s: &NetSummary, rows: &[RevRow], unreconciled: i64, vat_registered: bool, hosting_month: i64, flash: Option<&str>) -> Markup {
    let line = |label: &str, v: i64, minus: bool| html! { tr { td { (label) } td.n { @if minus && v != 0 { "−" (gbp(v)) } @else { (gbp(v)) } } } };
    layout("Net revenue", true, html! {
        @if let Some(f) = flash { div.flash role="status" { (f) } }
        div.row { h1 style="margin:0 auto 0 0" { "Net revenue" }
            @for d in [7i64, 30, 90, 365] { a.btn.(if d == days { "p" } else { "" }) href={ "/hq/revenue?days=" (d) } { (d) " days" } } }
        div.grid.g3 style="margin-top:14px" {
            div.card.kpi { b { (gbp(s.gross)) } span { "Gross receipts" } }
            div.card.kpi { b { (gbp(s.net_revenue)) } span { "Net revenue (after Stripe fees and refunds)" } }
            div.card.kpi { b { (gbp(s.net_profit)) } span { "Net profit" @if let Some(m) = s.margin_bps { " · " (m / 100) "." (format!("{:02}", (m % 100).abs())) "% margin" } } }
        }
        div.grid.g2 style="margin-top:14px" {
            div.card {
                h3 { "Waterfall, last " (days) " days" }
                table { tbody {
                    (line("Gross receipts", s.gross, false))
                    (line("Stripe fees", s.stripe_fees, true))
                    (line("Refunds", s.refunds, true))
                    tr { th { "Net revenue" } th.n { (gbp(s.net_revenue)) } }
                    (line(if vat_registered { "Output VAT (1/6 of VAT-inclusive receipts)" } else { "VAT (not registered)" }, s.vat, true))
                    (line("Model spend (department runs)", s.model_spend, true))
                    (line("Hosting (pro rata)", s.hosting, true))
                    (line("Other expenses", s.other_expenses, true))
                    tr { th { "Net profit" } th.n { (gbp(s.net_profit)) } }
                } }
                p.mut.small { "Hosting set to " (gbp(hosting_month)) " a month (" code { "HOSTING_GBP_MONTH" } "). VAT registered: " (if vat_registered { "yes" } else { "no" }) " (" code { "VAT_REGISTERED" } ")." }
                @if unreconciled > 0 {
                    form method="post" action="/hq/revenue/reconcile" {
                        p.small { (unreconciled) " charge(s) have no Stripe fee recorded yet, so net revenue is overstated until they're reconciled." }
                        button.btn type="submit" { "Fetch fees from Stripe" }
                    }
                }
            }
            div.card {
                h3 { "Add an expense" }
                form method="post" action="/hq/expenses" {
                    label for="label" { "What" } input id="label" name="label" required maxlength="120";
                    div.grid.g2 {
                        div { label for="amount" { "Amount (£)" } input id="amount" name="amount" required inputmode="decimal" pattern="[0-9]+(\\.[0-9]{1,2})?"; }
                        div { label for="date" { "Date" } input id="date" type="date" name="spent_on"; }
                    }
                    button.btn type="submit" style="margin-top:10px" { "Save expense" }
                }
                p.mut.small { "The Manager can read this ledger at " code { "GET /api/revenue?days=30" } "." }
            }
        }
        h2 style="margin-top:26px" { "Revenue events" }
        div.scroll { table {
            thead { tr { th { "When" } th { "Type" } th { "Offer" } th { "Customer" } th.n { "Amount" } th.n { "Stripe fee" } } }
            tbody {
                @for r in rows { tr { td { (r.at) } td { (r.kind) } td { (r.offer) } td { (r.email) } td.n { (gbp(r.amount)) } td.n { @match r.fee { Some(f) => { (gbp(f)) } None => { span.mut { "pending" } } } } } }
                @if rows.is_empty() { tr { td.mut colspan="6" { "No payments yet." } } }
            }
        } }
    })
}

pub struct WaitRow { pub email: String, pub interest: String, pub at: String }

pub fn marketing(strategy_html: &str, waitlist: &[WaitRow], total: i64, offer_counts: &[(String, i64, i64)]) -> Markup {
    layout("Marketing", true, html! {
        h1 { "Marketing" }
        div.grid.g2 {
            div.card {
                h3 { "Offers, last 30 days" }
                table { thead { tr { th { "Offer" } th.n { "Sales" } th.n { "Gross" } } }
                    tbody { @for (o, n, g) in offer_counts { tr { td { (o) } td.n { (n) } td.n { (gbp(*g)) } } } } }
            }
            div.card {
                h3 { "Waitlist (" (total) ")" }
                @for w in waitlist { p.small { (w.email) @if !w.interest.is_empty() { " · " span.mut { (w.interest) } } br; span.mut { (w.at) } } }
                @if waitlist.is_empty() { p.mut { "No sign-ups yet." } }
            }
        }
        div.card style="margin-top:16px" { (PreEscaped(strategy_html)) }
    })
}
