# SoloDept HQ: marketing strategy

*App:* **solodept-hq** · *Owner:* Davian · *Supervised by:* The Manager · *Launch phase:* **Alpha** (Davian's own portfolio is the first workspace) · *Last updated:* 11 December 2026

## 1. Product marketing context

**One line.** SoloDept lets a one-person company run AI agent departments that live in Slack, remember what they learn, and earn autonomy through feedback, with a ledger that shows net profit rather than gross.

**Who it's for (ICP).** Solo founders and two- or three-person studios running one to fifteen small software products, who already use Claude or ChatGPT every day but still do support, ads, SEO and reporting by hand. UK first.

**Who it's not for.** Teams that want a chatbot for customers only, companies that need SOC 2 today, and anyone expecting agents to publish or spend without approval.

**Pain in their words.** "I've got more products than hours." "I tried agents and they kept forgetting what I told them." "I don't know what I actually make after Stripe fees and API bills."

**Why SoloDept.** Written specs per department, three-part memory (facts, logbook, lessons), autonomy that is earned (6, 12 and 20 passable runs in a row), human approval for anything public or paid, daily spend caps, and net revenue after fees, refunds, VAT, model spend and hosting.

**Honest proof only.** There are no customers yet. Proof is Davian's own workspace: real departments, real lessons and real net revenue for his apps, shown with his permission. No invented testimonials, logos or user counts.

## 2. North Star and inputs

| Metric | Definition | Source |
|---|---|---|
| **North Star: departments at L2 or above in paying workspaces** | count, weekly | `EVENT type=autonomy_promoted` + Stripe customers |
| Waitlist sign-ups | per week | `EVENT type=waitlist_signup` |
| Checkout starts → completions | per week, per Offer | `EVENT type=checkout_started` / `checkout_completed` |
| Net revenue | gross − Stripe fees − refunds | `GET /api/revenue?days=7` |
| Net profit margin | net profit ÷ gross | `GET /api/revenue?days=30` |

## 3. Offers

| Offer | Price | Role in the funnel |
|---|---|---|
| SoloDept Kit | £249 one-off | Entry product for technical founders |
| Done-with-you install | £1,950 | High-touch, learns what templates need to change |
| Hosted Starter | £149/month + usage | Recurring core |
| Hosted Studio | £449/month + usage | Portfolio builders; upsell from Starter |

Pricing playbook: hold these prices through Alpha and Beta. Review at 10 paying hosted customers. Usage passes through at cost + 20%.

## 4. Channels (ORB: everything points to the owned waitlist)

| Type | Channel | What we do | Points to |
|---|---|---|---|
| Owned | Waitlist + weekly build notes | "How my departments ran my portfolio this week": real lessons, real net revenue | Kit / Hosted |
| Owned | solodept-hq site, `/llms.txt` | Pricing on the page, how it works, AI-search friendly | Waitlist, Checkout |
| Rented | X / LinkedIn build-in-public | Screenshots of HQ: promotions, approvals, spend caps. Disclose "I built this". | Waitlist |
| Rented | Indie Hackers, r/SaaS, r/Entrepreneur | 4 helpful posts with no link for every 1 that links, following each community's rules | Waitlist |
| Borrowed | Replies to the agent-department discussion around the Greg Isenberg × Kenshi Arasaki episode (9 Dec 2026) | Add the memory/autonomy lessons we learned, without hijacking threads | Waitlist |
| Borrowed | Directories: skills.sh, Claude plugin lists, Product Hunt (Beta phase) | Listing for the Kit | Site |

B2B email follows PECR: corporate addresses published on the company's own site, an opt-out line in every email, and never re-contact an opt-out. Marketing Ops drafts emails as Gmail drafts only; Davian sends.

## 5. Growth loop (one, mastered first)

**Build-in-public loop:** departments run Davian's portfolio → lessons and net-revenue screenshots become weekly notes → notes bring waitlist sign-ups → sign-ups buy the Kit → Kit buyers share their own department wins (with permission) → more notes.

## 6. Experiments (sequential before/after, 14 days, directional only)

| ID | Hypothesis | Metric: before → target | Guardrail |
|---|---|---|---|
| S-001 | Because visitors can't yet see HQ, we believe adding a 60-second screen recording of a department being promoted above the pricing will raise waitlist sign-ups for founder visitors. We'll know when sign-up rate moves from baseline to +3 points within 14 days. | waitlist sign-ups ÷ visits | checkout starts don't fall |
| S-002 | Because the Kit is the easiest yes, we believe a "Kit + 30-minute setup call" bundle at £299 will lift Kit checkouts. | Kit completions/week: baseline → ×1.5 | refund rate ≤ 1 in 10 |
| S-003 | Because founders fear runaway API bills, we believe putting "daily spend caps per department" in the hero will raise Hosted Starter checkout starts. | Starter checkout starts/week: baseline → +2 | waitlist sign-ups don't fall |

## 7. Proposals for Davian (agents draft, Davian acts)

- **M-001** Add a demo recording to the landing page (needed for S-001).
- **M-002** Set `STRIPE_SECRET_KEY` and `STRIPE_WEBHOOK_SECRET` on Railway, then create the webhook for `checkout.session.completed`, `charge.succeeded` and `charge.refunded`.
- **M-003** Connect Listmonk or Gmail to send weekly build notes to the waitlist.
- **M-004** Point The Manager at `GET /api/revenue` with `AGENT_TOKEN`, so SoloDept appears in the portfolio revenue worksheet with **net** revenue, not gross.

## 8. 30-day launch checklist (Alpha → Beta)

- [ ] Week 1: Finance Ops, Marketing Ops, SEO Ops and LLM Ops running on Davian's portfolio; first lessons logged
- [ ] Week 2: The Manager reading `/api/revenue`; first weekly build note sent
- [ ] Week 3: Kit packaged; Stripe live keys; thread "I run my app portfolio with 10 AI departments"
- [ ] Week 4: 3 done-with-you installs offered; Hosted Starter open to the waitlist; review S-001
