//! Parser intent (JSONL) untuk loop autonomous.
//!
//! Provenance: Blueprint v0.4 sha256 `993903aa...` §6.3.8 (input kandidat),
//! §12.4 (tidak ada default optimistis: field wajib hilang = error), R9.
//!
//! Format satu baris = satu objek JSON. Semua angka wajib eksplisit; tidak ada
//! nilai default dan tidak ada pembulatan diam-diam.

#![forbid(unsafe_code)]

use flh_domain::Amount;

use crate::json::Json;
use crate::live::Intent;
use crate::tx::{parse_address, parse_selector};

fn required<'a>(value: &'a Json, key: &str) -> Result<&'a Json, String> {
    value
        .get(key)
        .ok_or_else(|| format!("field '{key}' wajib ada"))
}

fn u128_of(value: &Json, key: &str) -> Result<u128, String> {
    required(value, key)?
        .as_u128()
        .ok_or_else(|| format!("field '{key}' harus bilangan bulat >= 0"))
}

fn u8_of(value: &Json, key: &str) -> Result<u8, String> {
    let raw = u128_of(value, key)?;
    if raw > u8::MAX as u128 {
        return Err(format!("field '{key}' melebihi u8"));
    }
    Ok(raw as u8)
}

fn u64_of(value: &Json, key: &str) -> Result<u64, String> {
    let raw = u128_of(value, key)?;
    if raw > u64::MAX as u128 {
        return Err(format!("field '{key}' melebihi u64"));
    }
    Ok(raw as u64)
}

fn string_of(value: &Json, key: &str) -> Result<String, String> {
    required(value, key)?
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("field '{key}' harus string"))
}

fn amount_of(value: &Json, key: &str) -> Result<Amount, String> {
    let raw = u128_of(value, &format!("{key}_raw"))?;
    let decimals = u8_of(value, &format!("{key}_decimals"))?;
    Ok(Amount::new(raw, decimals))
}

/// Parse satu objek intent. Field asing diabaikan; field wajib hilang = error.
pub fn parse_intent(value: &Json) -> Result<Intent, String> {
    let receiver_hex = string_of(value, "receiver")?;
    let receiver = parse_address(&receiver_hex)
        .ok_or_else(|| "field 'receiver' harus alamat 20 byte".to_string())?;
    let selector_hex = string_of(value, "selector")?;
    let selector = parse_selector(&selector_hex)
        .ok_or_else(|| "field 'selector' harus 4 byte hex".to_string())?;
    let token_hex = string_of(value, "token")?;
    let token = parse_address(&token_hex)
        .ok_or_else(|| "field 'token' harus alamat 20 byte".to_string())?;

    Ok(Intent {
        id: string_of(value, "id")?,
        chain_id: u64_of(value, "chain_id")?,
        receiver,
        selector,
        token,
        amount_raw: u128_of(value, "amount_raw")?,
        asset_decimals: u8_of(value, "asset_decimals")?,
        native_decimals: u8_of(value, "native_decimals")?,
        est_net_profit: amount_of(value, "est_net_profit")?,
        gas_limit: u128_of(value, "gas_limit")?,
        max_fee_per_gas: u128_of(value, "max_fee_per_gas")?,
        max_priority_fee_per_gas: u128_of(value, "max_priority_fee_per_gas")?,
        expiry_ms: u64_of(value, "expiry_ms")?,
        snapshot_ms: u64_of(value, "snapshot_ms")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse;

    fn sample() -> String {
        r#"{
            "id": "cand-1",
            "chain_id": 11155111,
            "receiver": "0x1111111111111111111111111111111111111111",
            "selector": "0xdeadbeef",
            "token": "0x2222222222222222222222222222222222222222",
            "amount_raw": "1000000000",
            "asset_decimals": 6,
            "native_decimals": 18,
            "est_net_profit_raw": "5000000",
            "est_net_profit_decimals": 6,
            "gas_limit": 250000,
            "max_fee_per_gas": "2000000000",
            "max_priority_fee_per_gas": "1000000000",
            "expiry_ms": 2000,
            "snapshot_ms": 1000
        }"#
        .to_string()
    }

    #[test]
    fn parses_complete_intent() {
        let json = parse(&sample()).expect("json valid");
        let intent = parse_intent(&json).expect("intent valid");
        assert_eq!(intent.id, "cand-1");
        assert_eq!(intent.chain_id, 11_155_111);
        assert_eq!(intent.receiver.len(), 20);
        assert_eq!(intent.selector, [0xde, 0xad, 0xbe, 0xef]);
        assert_eq!(intent.est_net_profit.raw(), 5_000_000);
        assert_eq!(intent.gas_limit, 250_000);
    }

    #[test]
    fn missing_field_is_rejected() {
        let json = parse(r#"{"id":"x"}"#).expect("json valid");
        let err = parse_intent(&json).unwrap_err();
        assert!(err.contains("receiver"), "unexpected: {err}");
    }

    #[test]
    fn bad_address_and_selector_are_rejected() {
        let mut text = sample();
        text = text.replace("\"0x1111111111111111111111111111111111111111\"", "\"0x11\"");
        let json = parse(&text).expect("json valid");
        assert!(parse_intent(&json).unwrap_err().contains("receiver"));

        let mut text = sample();
        text = text.replace("\"0xdeadbeef\"", "\"0xdead\"");
        let json = parse(&text).expect("json valid");
        assert!(parse_intent(&json).unwrap_err().contains("selector"));
    }

    #[test]
    fn decimal_overflow_is_rejected() {
        let text = sample().replace("\"asset_decimals\": 6", "\"asset_decimals\": 300");
        let json = parse(&text).expect("json valid");
        assert!(parse_intent(&json).unwrap_err().contains("asset_decimals"));
    }

    #[test]
    fn no_implicit_defaults_for_amount() {
        let text = sample().replace("\"amount_raw\": \"1000000000\",", "");
        let json = parse(&text).expect("json valid");
        assert!(parse_intent(&json).unwrap_err().contains("amount_raw"));
    }
}
