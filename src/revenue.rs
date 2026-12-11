//! Net revenue and net profit.
//!
//! Net revenue = gross receipts − Stripe fees − refunds            (what actually lands in the bank)
//! Net profit  = net revenue − output VAT − model spend − hosting − other expenses
//!
//! All money is integer pence. Prices are VAT-inclusive, so when VAT-registered the
//! output VAT on a receipt is 1/6 of it (20% standard rate). Refunds reduce the VAT base.

use serde::Serialize;

#[derive(Debug, Default, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Ledger {
    pub gross: i64,
    pub stripe_fees: i64,
    pub refunds: i64,
    pub model_spend: i64,
    pub hosting: i64,
    pub other_expenses: i64,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct NetSummary {
    pub gross: i64,
    pub stripe_fees: i64,
    pub refunds: i64,
    pub net_revenue: i64,
    pub vat: i64,
    pub model_spend: i64,
    pub hosting: i64,
    pub other_expenses: i64,
    pub net_profit: i64,
    /// Net profit as a share of gross, in basis points (None when gross is zero).
    pub margin_bps: Option<i64>,
}

/// Output VAT contained in a VAT-inclusive amount at 20% (= amount / 6), rounded to nearest penny.
pub fn vat_in_inclusive(pence: i64) -> i64 {
    // integer round-half-up of pence/6
    (pence * 10 / 6 + 5) / 10
}

pub fn summarise(l: Ledger, vat_registered: bool) -> NetSummary {
    let net_revenue = l.gross - l.stripe_fees - l.refunds;
    let vat = if vat_registered { vat_in_inclusive((l.gross - l.refunds).max(0)) } else { 0 };
    let net_profit = net_revenue - vat - l.model_spend - l.hosting - l.other_expenses;
    let margin_bps = if l.gross > 0 { Some(net_profit * 10_000 / l.gross) } else { None };
    NetSummary {
        gross: l.gross,
        stripe_fees: l.stripe_fees,
        refunds: l.refunds,
        net_revenue,
        vat,
        model_spend: l.model_spend,
        hosting: l.hosting,
        other_expenses: l.other_expenses,
        net_profit,
        margin_bps,
    }
}

/// Monthly hosting cost spread over a period of `days` (30-day month), rounded up.
pub fn prorate_hosting(monthly_pence: i64, days: i64) -> i64 {
    (monthly_pence * days + 29) / 30
}

pub fn gbp(pence: i64) -> String {
    let sign = if pence < 0 { "−" } else { "" };
    let p = pence.abs();
    let pounds = p / 100;
    let mut s = pounds.to_string();
    let mut i = s.len() as isize - 3;
    while i > 0 {
        s.insert(i as usize, ',');
        i -= 3;
    }
    format!("{sign}£{s}.{:02}", p % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_revenue_and_profit() {
        // One £249 kit: Stripe UK card fee 1.5% + 20p = 393.5p -> Stripe reports 394
        let l = Ledger { gross: 24_900, stripe_fees: 394, refunds: 0, model_spend: 1_000, hosting: 500, other_expenses: 0 };
        let s = summarise(l, false);
        assert_eq!(s.net_revenue, 24_506);
        assert_eq!(s.vat, 0);
        assert_eq!(s.net_profit, 23_006);
        let v = summarise(l, true);
        assert_eq!(v.vat, 4_150); // 24900/6
        assert_eq!(v.net_profit, 23_006 - 4_150);
    }

    #[test]
    fn refunds_reduce_revenue_and_vat_base() {
        let l = Ledger { gross: 30_000, stripe_fees: 470, refunds: 14_900, ..Default::default() };
        let s = summarise(l, true);
        assert_eq!(s.net_revenue, 30_000 - 470 - 14_900);
        assert_eq!(s.vat, vat_in_inclusive(15_100));
    }

    #[test]
    fn formatting() {
        assert_eq!(gbp(195_000), "£1,950.00");
        assert_eq!(gbp(-394), "−£3.94");
        assert_eq!(gbp(5), "£0.05");
        assert_eq!(prorate_hosting(3_000, 7), 700);
    }
}
