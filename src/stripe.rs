//! Stripe integration over the REST API (no SDK): Checkout Sessions, webhook signature
//! verification, and fee reconciliation through balance transactions.

use crate::domain::Offer;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;
use subtle::ConstantTimeEq;

const API: &str = "https://api.stripe.com/v1";

#[derive(Clone)]
pub struct Stripe {
    pub secret_key: Option<String>,
    pub webhook_secret: Option<String>,
    http: reqwest::Client,
}

impl Stripe {
    pub fn from_env() -> Self {
        let nonempty = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        Self {
            secret_key: nonempty("STRIPE_SECRET_KEY"),
            webhook_secret: nonempty("STRIPE_WEBHOOK_SECRET"),
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(20))
                .build()
                .expect("http client"),
        }
    }

    pub fn configured(&self) -> bool {
        self.secret_key.is_some()
    }

    pub fn is_test_mode(&self) -> bool {
        self.secret_key.as_deref().map(|k| k.starts_with("sk_test") || k.starts_with("rk_test")).unwrap_or(true)
    }

    /// Create a Checkout Session for an offer and return its hosted URL.
    pub async fn create_checkout(&self, offer: &Offer, base_url: &str) -> Result<String, String> {
        let key = self.secret_key.as_ref().ok_or("Stripe is not configured yet")?;
        let mut f: Vec<(String, String)> = vec![
            ("mode".into(), if offer.recurring { "subscription" } else { "payment" }.into()),
            ("success_url".into(), format!("{base_url}/thanks?session_id={{CHECKOUT_SESSION_ID}}")),
            ("cancel_url".into(), format!("{base_url}/#pricing")),
            ("line_items[0][quantity]".into(), "1".into()),
            ("line_items[0][price_data][currency]".into(), "gbp".into()),
            ("line_items[0][price_data][unit_amount]".into(), offer.pence.to_string()),
            ("line_items[0][price_data][product_data][name]".into(), offer.name.into()),
            ("line_items[0][price_data][product_data][description]".into(), offer.blurb.into()),
            ("metadata[offer]".into(), offer.code.into()),
            ("allow_promotion_codes".into(), "true".into()),
            ("billing_address_collection".into(), "auto".into()),
        ];
        if offer.recurring {
            f.push(("line_items[0][price_data][recurring][interval]".into(), "month".into()));
            f.push(("subscription_data[metadata][offer]".into(), offer.code.into()));
        } else {
            f.push(("customer_creation".into(), "always".into()));
            f.push(("payment_intent_data[metadata][offer]".into(), offer.code.into()));
        }
        let resp = self
            .http
            .post(format!("{API}/checkout/sessions"))
            .basic_auth(key, Some(""))
            .form(&f)
            .send()
            .await
            .map_err(|e| format!("Stripe request failed: {e}"))?;
        let status = resp.status();
        let v: Value = resp.json().await.map_err(|e| format!("Stripe response unreadable: {e}"))?;
        if !status.is_success() {
            return Err(v["error"]["message"].as_str().unwrap_or("Stripe error").to_string());
        }
        v["url"].as_str().map(str::to_string).ok_or_else(|| "Stripe returned no URL".into())
    }

    async fn get(&self, path: &str) -> Result<Value, String> {
        let key = self.secret_key.as_ref().ok_or("Stripe is not configured")?;
        let resp = self
            .http
            .get(format!("{API}/{path}"))
            .basic_auth(key, Some(""))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let ok = resp.status().is_success();
        let v: Value = resp.json().await.map_err(|e| e.to_string())?;
        if ok { Ok(v) } else { Err(v["error"]["message"].as_str().unwrap_or("Stripe error").into()) }
    }

    /// Return (balance_transaction id, fee in minor units) for a charge, if Stripe has settled it.
    pub async fn charge_fee(&self, charge_id: &str) -> Result<Option<(String, i64)>, String> {
        let ch = self.get(&format!("charges/{charge_id}")).await?;
        let Some(bt) = ch["balance_transaction"].as_str() else { return Ok(None) };
        let txn = self.get(&format!("balance_transactions/{bt}")).await?;
        Ok(txn["fee"].as_i64().map(|fee| (bt.to_string(), fee)))
    }
}

/// Verify a `Stripe-Signature` header (scheme v1, 5-minute tolerance).
pub fn verify_signature(payload: &[u8], header: &str, secret: &str, now_unix: i64) -> bool {
    let mut ts: Option<i64> = None;
    let mut sigs: Vec<&str> = vec![];
    for part in header.split(',') {
        let mut kv = part.trim().splitn(2, '=');
        match (kv.next(), kv.next()) {
            (Some("t"), Some(v)) => ts = v.parse().ok(),
            (Some("v1"), Some(v)) => sigs.push(v),
            _ => {}
        }
    }
    let Some(t) = ts else { return false };
    if (now_unix - t).abs() > 300 {
        return false;
    }
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("hmac key");
    mac.update(t.to_string().as_bytes());
    mac.update(b".");
    mac.update(payload);
    let expected = hex::encode(mac.finalize().into_bytes());
    sigs.iter().any(|s| s.as_bytes().ct_eq(expected.as_bytes()).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(payload: &str, secret: &str, t: i64) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(format!("{t}.{payload}").as_bytes());
        format!("t={t},v1={}", hex::encode(mac.finalize().into_bytes()))
    }

    #[test]
    fn signature_roundtrip() {
        let h = sign("{\"id\":\"evt_1\"}", "whsec_test", 1_000);
        assert!(verify_signature(b"{\"id\":\"evt_1\"}", &h, "whsec_test", 1_100));
        assert!(!verify_signature(b"{\"id\":\"evt_2\"}", &h, "whsec_test", 1_100));
        assert!(!verify_signature(b"{\"id\":\"evt_1\"}", &h, "whsec_other", 1_100));
        assert!(!verify_signature(b"{\"id\":\"evt_1\"}", &h, "whsec_test", 2_000)); // too old
    }
}
