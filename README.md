# SoloDept HQ

Run AI agent **departments** for a one-person company: written specs, three-part memory, autonomy earned through feedback, human approval for anything public or paid, and a **net-revenue ledger** wired to Stripe.

Built from the SoloDept product report (Dec 2026), which drew on the Greg Isenberg × Kenshi Arasaki episode "Build a 1-Person Business with AI Agents".

Stack: Rust (Axum, Tokio) · HTMX (served from the binary) · PostgreSQL (sqlx) · Stripe REST API · Railway.

## Domain model

| Term | Meaning |
|---|---|
| **Department** | A unit of agent work with a 9-part spec (mission, tasks, data sources, tools, guardrails, schedule, metric, daily spend cap, autonomy). Ten are seeded: nine from the episode plus Compliance Ops. |
| **AutonomyLevel** | L0 shadow → L1 approve each → L2 approve batch → L3 autonomous. Promotion needs 6, 12 then 20 passable runs in a row. A miss resets the streak. |
| **Run** | One piece of work. Kind is `internal`, `publish` or `spend`. Publish and spend **always** need approval. Internal runs need approval below L2. |
| **Memory** | `fact` (loaded every run), `logbook` (written automatically), `lesson` (your "why" feedback). Postgres full-text recall. Export as Markdown. |
| **RevenueEvent** | One row per Stripe charge or cumulative refund, with Stripe's real fee from the balance transaction. |

## Net revenue

```
Net revenue = gross receipts − Stripe fees − refunds
Net profit  = net revenue − output VAT (if VAT_REGISTERED) − model spend − hosting (pro rata) − expenses
```

Prices are VAT-inclusive, so output VAT is 1/6 of receipts net of refunds. All maths is in integer pence and unit-tested (`cargo test`).

## Environment variables

| Variable | Required | Purpose |
|---|---|---|
| `DATABASE_URL` | yes | Postgres connection (Railway reference `${{Postgres.DATABASE_URL}}`) |
| `ADMIN_TOKEN` | yes, for HQ | Long random string you type to log into `/hq` |
| `AGENT_TOKEN` | for agents | Bearer token for `/api/*` (The Manager, scheduled agents) |
| `STRIPE_SECRET_KEY` | for payments | `sk_test_…` first, then `sk_live_…` |
| `STRIPE_WEBHOOK_SECRET` | for payments | `whsec_…` from the webhook endpoint below |
| `SLACK_WEBHOOK_URL` | optional | Incoming webhook for approvals, promotions, sales and refunds |
| `VAT_REGISTERED` | optional | `true` to deduct output VAT (default `false`) |
| `HOSTING_GBP_MONTH` | optional | Default `20` |
| `CHEAP_GBP_PER_MTOK` / `FRONTIER_GBP_PER_MTOK` | optional | Model prices for run costs (default 0.40 / 6.00) |
| `PUBLIC_URL` | optional | Overrides `RAILWAY_PUBLIC_DOMAIN` for Stripe redirect URLs |

## Stripe setup

1. Set `STRIPE_SECRET_KEY` on the Railway service.
2. In Stripe → Developers → Webhooks, add an endpoint `https://<your-domain>/stripe/webhook` with events `checkout.session.completed`, `charge.succeeded` and `charge.refunded`.
3. Copy the signing secret into `STRIPE_WEBHOOK_SECRET`.

Products and prices are created inline by Checkout from the offers in `src/domain.rs`, so there's nothing to set up in the Stripe catalogue.

## Agent API

```http
POST /api/runs            Authorization: Bearer $AGENT_TOKEN
{"department":"seo-ops","summary":"Draft page for 'council tax band check'","kind":"publish","model_tier":"frontier","tokens":42000}
→ 201 {"id":12,"status":"pending_approval","proceed":false,...}   429 when the daily spend cap is hit

GET /api/memory/seo-ops?q=council tax    → facts + most relevant lessons/logbook
GET /api/revenue?days=30                  → net revenue summary in pence (for The Manager)
```

Logs carry `EVENT app=solodept-hq type=…` lines (waitlist_signup, checkout_started, checkout_completed, revenue, refund, run, approval, autonomy_promoted, spend_cap_hit) for The Manager.

## Marketing

See [MARKETING.md](MARKETING.md), which is also rendered at `/hq/marketing`.

## Not built yet (next steps from the report)

- Slack **Events API** (two-way: approve from Slack, one channel per department). Outbound notifications work today.
- Git-backed memory sync and pgvector embeddings (full-text recall for now).
- New Agent interviewer UI and a usage-based billing meter for hosted plans.
