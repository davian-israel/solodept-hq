//! Domain model (ubiquitous language from the SoloDept report):
//! Company → Department (defined by a 9-part Spec, operates at an AutonomyLevel)
//! Department executes Runs; a Run may require Approval; Feedback on a Run becomes a Lesson
//! stored in the department's MemoryStore (facts · logbook · lessons).
//! Offers are what we sell; RevenueEvents are what Stripe tells us happened.

use serde::{Deserialize, Serialize};

/// Autonomy is earned through feedback, never switched on (episode: passable ~iteration 6,
/// better than the founder on narrow tasks ~iteration 20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutonomyLevel {
    Shadow = 0,
    ApproveEach = 1,
    ApproveBatch = 2,
    Autonomous = 3,
}

impl AutonomyLevel {
    pub fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::ApproveEach,
            2 => Self::ApproveBatch,
            3 => Self::Autonomous,
            _ => Self::Shadow,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Shadow => "L0 shadow",
            Self::ApproveEach => "L1 approve each",
            Self::ApproveBatch => "L2 approve batch",
            Self::Autonomous => "L3 autonomous",
        }
    }
    pub fn css(self) -> &'static str {
        match self {
            Self::Shadow => "l0",
            Self::ApproveEach => "l1",
            Self::ApproveBatch => "l2",
            Self::Autonomous => "l3",
        }
    }
    /// Consecutive passable runs needed to be promoted *to* the next level.
    pub fn promotion_streak(self) -> Option<i32> {
        match self {
            Self::Shadow => Some(6),
            Self::ApproveEach => Some(12),
            Self::ApproveBatch => Some(20),
            Self::Autonomous => None,
        }
    }
    pub fn next(self) -> Self {
        Self::from_i32((self as i32 + 1).min(3))
    }
}

/// What a run does to the outside world. Publishing and spending ALWAYS need a human,
/// whatever the department's autonomy level (house rule from the episode).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunKind {
    Internal,
    Publish,
    Spend,
}

impl RunKind {
    pub fn parse(s: &str) -> Self {
        match s {
            "publish" => Self::Publish,
            "spend" => Self::Spend,
            _ => Self::Internal,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Internal => "internal",
            Self::Publish => "publish",
            Self::Spend => "spend",
        }
    }
}

/// Does this run need a human before it takes effect?
pub fn needs_approval(level: AutonomyLevel, kind: RunKind) -> bool {
    match kind {
        RunKind::Publish | RunKind::Spend => true,
        RunKind::Internal => matches!(level, AutonomyLevel::Shadow | AutonomyLevel::ApproveEach),
    }
}

/// Model tiers used by LLM Ops routing. Prices are GBP per million tokens (blended in/out),
/// overridable with env vars CHEAP_GBP_PER_MTOK / FRONTIER_GBP_PER_MTOK.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelTier {
    Cheap,
    Frontier,
}

impl ModelTier {
    pub fn parse(s: &str) -> Self {
        if s.eq_ignore_ascii_case("frontier") { Self::Frontier } else { Self::Cheap }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cheap => "cheap",
            Self::Frontier => "frontier",
        }
    }
}

pub struct Pricing {
    pub cheap_gbp_per_mtok: f64,
    pub frontier_gbp_per_mtok: f64,
}

impl Pricing {
    /// Cost of one run in pence, rounded up so spend is never under-reported.
    pub fn run_cost_pence(&self, tier: ModelTier, tokens: i64) -> i64 {
        let per_m = match tier {
            ModelTier::Cheap => self.cheap_gbp_per_mtok,
            ModelTier::Frontier => self.frontier_gbp_per_mtok,
        };
        ((tokens.max(0) as f64 / 1_000_000.0) * per_m * 100.0).ceil() as i64
    }
}

/// An Offer is something we sell through Stripe Checkout. Prices are VAT-inclusive pence.
#[derive(Debug, Clone, Copy)]
pub struct Offer {
    pub code: &'static str,
    pub name: &'static str,
    pub pence: i64,
    pub recurring: bool,
    pub blurb: &'static str,
    pub audience: &'static str,
}

pub const OFFERS: &[Offer] = &[
    Offer { code: "kit", name: "SoloDept Kit", pence: 24_900, recurring: false,
        blurb: "Source licence for the Rust engine, Slack setup, 10 department templates, memory skeleton and the New Agent interviewer.",
        audience: "Technical founders who self-host" },
    Offer { code: "dwy", name: "Done-with-you install", pence: 195_000, recurring: false,
        blurb: "Two-week install: three departments configured on your data, Slack wired up, autonomy reviews at weeks 1 and 2.",
        audience: "Agencies, small studios, e-commerce" },
    Offer { code: "starter", name: "Hosted Starter", pence: 14_900, recurring: true,
        blurb: "3 departments, managed hosting, LLM Ops spend caps, weekly lessons digest. Model usage billed at cost + 20%.",
        audience: "Solo founders with 1–3 products" },
    Offer { code: "studio", name: "Hosted Studio", pence: 44_900, recurring: true,
        blurb: "Up to 10 departments, New Agent unlocked, portfolio revenue board. Model usage billed at cost + 20%.",
        audience: "Portfolio builders" },
];

pub fn offer(code: &str) -> Option<&'static Offer> {
    OFFERS.iter().find(|o| o.code == code)
}

/// Department templates seeded on first boot: nine named in the episode plus UK compliance.
pub struct DeptTemplate {
    pub slug: &'static str,
    pub name: &'static str,
    pub mission: &'static str,
    pub tasks: &'static str,
    pub data_sources: &'static str,
    pub tools: &'static str,
    pub guardrails: &'static str,
    pub schedule: &'static str,
    pub metric: &'static str,
    pub level: i32,
    pub from_video: bool,
}

pub const DEPARTMENTS: &[DeptTemplate] = &[
    DeptTemplate { slug: "customer-support", name: "Customer Support", mission: "Answer customers fast and well, and hand off anything risky.",
        tasks: "Reply to tickets and app-store reviews; tag bugs; issue refunds within policy", data_sources: "Help desk inbox, app reviews, FAQ facts",
        tools: "Email/helpdesk API, Stripe read", guardrails: "Refunds over £20, legal or abuse topics go to a human", schedule: "Every 10 minutes",
        metric: "First-reply time, CSAT, escalation rate", level: 0, from_video: true },
    DeptTemplate { slug: "product-performance", name: "Product Performance", mission: "Spot what is changing in usage and revenue before you do.",
        tasks: "Daily KPI digest, anomaly alerts, cohort notes", data_sources: "Analytics, Stripe, database read replica",
        tools: "SQL (read-only), charts", guardrails: "Read-only; never changes data", schedule: "Daily 07:00 + on anomaly",
        metric: "Alerts acted on, false-alarm rate", level: 0, from_video: true },
    DeptTemplate { slug: "creative-ops", name: "Creative Ops", mission: "Produce and refresh ad creative at volume.",
        tasks: "Ideas → scripts → assets → variants; kill losers", data_sources: "Ad account stats, brand facts, lessons",
        tools: "Image/video generation, ad platform drafts", guardrails: "Nothing goes live without a human go/no-go", schedule: "Twice daily",
        metric: "Winning-ad rate, cost per creative", level: 0, from_video: true },
    DeptTemplate { slug: "chat-qa", name: "Chat QA", mission: "Check what other agents and the product say before customers see it.",
        tasks: "Sample conversations and outputs, score against rules, file lessons", data_sources: "Transcripts, support replies, style rules",
        tools: "Scoring rubric, Slack threads", guardrails: "Can block, cannot publish", schedule: "Hourly sample",
        metric: "Defects caught before customers see them", level: 0, from_video: true },
    DeptTemplate { slug: "marketing-ops", name: "Marketing Ops", mission: "Run campaigns, emails and launches end to end.",
        tasks: "Email sequences, launch checklists, social calendar", data_sources: "Waitlist, CRM/Listmonk, brand facts",
        tools: "Listmonk, scheduler, Gmail drafts", guardrails: "Sends and spend need human approval; PECR for B2B email", schedule: "Daily",
        metric: "Leads, conversion by channel", level: 0, from_video: true },
    DeptTemplate { slug: "ugc-ops", name: "UGC Ops", mission: "Find and brief creators, and track their content.",
        tasks: "Creator shortlist, briefs, tracking sheet, payment requests", data_sources: "Creator lists, past results",
        tools: "Email drafts, sheet", guardrails: "Payments always human", schedule: "Weekly",
        metric: "Cost per usable video", level: 0, from_video: true },
    DeptTemplate { slug: "seo-ops", name: "SEO Ops", mission: "Grow organic and AI-search traffic.",
        tasks: "Keyword gaps, briefs, page drafts, schema, llms.txt", data_sources: "Search Console, site repo",
        tools: "Git pull requests, crawler", guardrails: "Merges need approval", schedule: "Weekly + on new page",
        metric: "Clicks, AI citations", level: 0, from_video: true },
    DeptTemplate { slug: "llm-ops", name: "LLM Ops", mission: "Keep every model fast, good and cheap.",
        tasks: "Benchmark providers on quality, cost, P50/P90 latency; route; alert on spend", data_sources: "Run log, provider pricing",
        tools: "Provider APIs, routing table", guardrails: "Daily spend cap per department", schedule: "Hourly",
        metric: "£ per successful run, latency", level: 0, from_video: true },
    DeptTemplate { slug: "new-agent", name: "New Agent", mission: "Build new departments when you describe a job.",
        tasks: "Interview you, decide extend vs spawn, write the 9-part spec, create the channel", data_sources: "All specs, company brain",
        tools: "Repo scaffolding, Slack admin", guardrails: "Spawns need your sign-off", schedule: "On request",
        metric: "Departments reaching L2 within 30 days", level: 0, from_video: true },
    DeptTemplate { slug: "compliance-ops", name: "Compliance Ops", mission: "Keep UK obligations (GDPR, CQC, Renters' Rights Act) current for each product.",
        tasks: "Watch GOV.UK/CQC updates, check copy and data flows, maintain registers", data_sources: "Regulation facts, product data maps",
        tools: "Web monitor, document drafts", guardrails: "Never gives legal advice externally; flags to a human", schedule: "Weekly",
        metric: "Issues caught, review dates met", level: 0, from_video: false },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publish_and_spend_always_need_approval() {
        for l in 0..=3 {
            let lvl = AutonomyLevel::from_i32(l);
            assert!(needs_approval(lvl, RunKind::Publish));
            assert!(needs_approval(lvl, RunKind::Spend));
        }
        assert!(!needs_approval(AutonomyLevel::Autonomous, RunKind::Internal));
        assert!(needs_approval(AutonomyLevel::Shadow, RunKind::Internal));
    }

    #[test]
    fn run_cost_rounds_up() {
        let p = Pricing { cheap_gbp_per_mtok: 0.40, frontier_gbp_per_mtok: 6.0 };
        assert_eq!(p.run_cost_pence(ModelTier::Frontier, 1_000_000), 600);
        assert_eq!(p.run_cost_pence(ModelTier::Cheap, 30_000), 2); // 1.2p -> 2p
    }
}
