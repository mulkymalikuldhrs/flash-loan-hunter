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
use crate::live::{Intent, MAX_ASSET_DECIMALS, MAX_NATIVE_DECIMALS, MIN_NATIVE_DECIMALS};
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

fn decimals_u8_range(value: &Json, key: &str, min: u8, max: u8) -> Result<u8, String> {
    let raw = u8_of(value, key)?;
    if raw < min || raw > max {
        return Err(format!(
            "field '{key}' di luar rentang wajar ({min}..={max})"
        ));
    }
    Ok(raw)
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
    let decimals = decimals_u8_range(value, &format!("{key}_decimals"), 0, MAX_ASSET_DECIMALS)?;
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
    if receiver.iter().all(|b| *b == 0) {
        return Err("field 'receiver' tidak boleh alamat nol".to_string());
    }
    if token.iter().all(|b| *b == 0) {
        return Err("field 'token' tidak boleh alamat nol".to_string());
    }

    let id = string_of(value, "id")?;
    if id.trim().is_empty() || id.chars().any(|c| c.is_control()) {
        return Err("field 'id' tidak boleh kosong/berkarakter kontrol".to_string());
    }
    let chain_id = u64_of(value, "chain_id")?;
    if chain_id == 0 {
        return Err("field 'chain_id' tidak boleh 0".to_string());
    }
    let amount_raw = u128_of(value, "amount_raw")?;
    if amount_raw == 0 {
        return Err("field 'amount_raw' tidak boleh 0".to_string());
    }
    let gas_limit = u128_of(value, "gas_limit")?;
    if gas_limit == 0 {
        return Err("field 'gas_limit' tidak boleh 0".to_string());
    }
    let max_fee_per_gas = u128_of(value, "max_fee_per_gas")?;
    if max_fee_per_gas == 0 {
        return Err("field 'max_fee_per_gas' tidak boleh 0".to_string());
    }
    let max_priority_fee_per_gas = u128_of(value, "max_priority_fee_per_gas")?;
    if max_priority_fee_per_gas > max_fee_per_gas {
        return Err("field 'max_priority_fee_per_gas' melebihi max_fee_per_gas".to_string());
    }
    let expiry_ms = u64_of(value, "expiry_ms")?;
    let snapshot_ms = u64_of(value, "snapshot_ms")?;
    if snapshot_ms > expiry_ms {
        return Err(format!(
            "field 'snapshot_ms' ({snapshot_ms}) tidak boleh melebihi field 'expiry_ms' ({expiry_ms})"
        ));
    }

    Ok(Intent {
        id,
        chain_id,
        receiver,
        selector,
        token,
        amount_raw,
        asset_decimals: decimals_u8_range(value, "asset_decimals", 0, MAX_ASSET_DECIMALS)?,
        native_decimals: decimals_u8_range(
            value,
            "native_decimals",
            MIN_NATIVE_DECIMALS,
            MAX_NATIVE_DECIMALS,
        )?,
        est_net_profit: amount_of(value, "est_net_profit")?,
        gas_limit,
        max_fee_per_gas,
        max_priority_fee_per_gas,
        expiry_ms,
        snapshot_ms,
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
    fn out_of_range_decimals_are_rejected() {
        let cases = [
            (
                "\"asset_decimals\": 6",
                "\"asset_decimals\": 31",
                "asset_decimals",
            ),
            (
                "\"native_decimals\": 18",
                "\"native_decimals\": 0",
                "native_decimals",
            ),
            (
                "\"native_decimals\": 18",
                "\"native_decimals\": 19",
                "native_decimals",
            ),
            (
                "\"est_net_profit_decimals\": 6",
                "\"est_net_profit_decimals\": 31",
                "est_net_profit_decimals",
            ),
        ];
        for (from, to, field) in cases {
            let text = sample().replace(from, to);
            let json = parse(&text).expect("json valid");
            let err = parse_intent(&json).unwrap_err();
            assert!(err.contains(field), "field '{field}' tidak disebut: {err}");
        }
    }

    #[test]
    fn boundary_decimals_are_accepted() {
        let json = parse(&sample().replace("\"asset_decimals\": 6", "\"asset_decimals\": 0"))
            .expect("json valid");
        let intent = parse_intent(&json).expect("asset 0 diterima");
        assert_eq!(intent.asset_decimals, 0);

        let text = sample()
            .replace("\"asset_decimals\": 6", "\"asset_decimals\": 30")
            .replace(
                "\"est_net_profit_decimals\": 6",
                "\"est_net_profit_decimals\": 30",
            );
        let json = parse(&text).expect("json valid");
        let intent = parse_intent(&json).expect("batas atas diterima");
        assert_eq!(intent.asset_decimals, 30);
        assert_eq!(intent.native_decimals, 18);
        assert_eq!(intent.est_net_profit.decimals(), 30);
    }

    #[test]
    fn zero_receiver_and_token_are_rejected() {
        for (from, field) in [
            (
                "\"receiver\": \"0x1111111111111111111111111111111111111111\"",
                "receiver",
            ),
            (
                "\"token\": \"0x2222222222222222222222222222222222222222\"",
                "token",
            ),
        ] {
            let zero = format!("\"{}\": \"0x{}\"", field, "0".repeat(40));
            let text = sample().replace(from, &zero);
            let json = parse(&text).expect("json valid");
            let err = parse_intent(&json).unwrap_err();
            assert!(err.contains(field), "{field} nol disebut: {err}");
        }
    }

    #[test]
    fn parser_rejects_zero_limits_and_control_id() {
        let cases = [
            ("\"chain_id\": 11155111", "\"chain_id\": 0", "chain_id"),
            (
                "\"amount_raw\": \"1000000000\"",
                "\"amount_raw\": \"0\"",
                "amount_raw",
            ),
            ("\"gas_limit\": 250000", "\"gas_limit\": 0", "gas_limit"),
            (
                "\"max_fee_per_gas\": \"2000000000\"",
                "\"max_fee_per_gas\": \"0\"",
                "max_fee_per_gas",
            ),
            (
                "\"max_priority_fee_per_gas\": \"1000000000\"",
                "\"max_priority_fee_per_gas\": \"3000000000\"",
                "max_priority_fee_per_gas",
            ),
            ("\"cand-1\"", "\"bad\\nid\"", "id"),
        ];
        for (from, to, field) in cases {
            let text = sample().replace(from, to);
            let json = parse(&text).expect("json valid");
            let err = parse_intent(&json).unwrap_err();
            assert!(err.contains(field), "{field}: {err}");
        }
    }

    #[test]
    fn no_implicit_defaults_for_amount() {
        let text = sample().replace("\"amount_raw\": \"1000000000\",", "");
        let json = parse(&text).expect("json valid");
        assert!(parse_intent(&json).unwrap_err().contains("amount_raw"));
    }

    #[test]
    fn empty_or_whitespace_id_is_rejected() {
        for bad in ["", "   "] {
            let text = sample().replace("\"cand-1\"", &format!("\"{bad}\""));
            let json = parse(&text).expect("json valid");
            let err = parse_intent(&json).unwrap_err();
            assert!(err.contains("id"), "id tidak disebut: {err}");
        }
    }

    #[test]
    fn snapshot_after_expiry_is_rejected() {
        let text = sample()
            .replace("\"expiry_ms\": 2000", "\"expiry_ms\": 500")
            .replace("\"snapshot_ms\": 1000", "\"snapshot_ms\": 1500");
        let json = parse(&text).expect("json valid");
        let err = parse_intent(&json).unwrap_err();
        assert!(err.contains("snapshot_ms"), "unexpected: {err}");
    }
}
