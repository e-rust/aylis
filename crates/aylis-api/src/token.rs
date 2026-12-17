//! O JWT do servidor: só HS256 (HMAC-SHA256), com a validade sempre exigida.

use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::hmac;
use serde_json::{Map, Value, json};

use crate::sessions::TokenMaker;
use crate::{ApiError, ApiUser};

/// O menor segredo aceito, em bytes: o tamanho da saída do HMAC-SHA256 (RFC 7518, 3.2).
pub const MIN_SECRET: usize = 32;

/// Os nomes que o servidor escreve: um dado do app com um deles não os troca.
const RESERVED: &[&str] = &["sub", "permissions", "iat", "exp", "nbf", "iss", "aud", "sid"];

pub struct Signer {
    key: hmac::Key,
    /// Outra chave, tirada do mesmo segredo: um token de renovação nunca passa por um de acesso.
    refresh_key: hmac::Key,
    issuer: String,
    lifetime: u64,
    session_lifetime: u64,
}

impl Signer {
    pub fn new(secret: &[u8], issuer: &str, lifetime_ms: u32, session_ms: u32) -> Self {
        let key = hmac::Key::new(hmac::HMAC_SHA256, secret);
        let refresh_key = hmac::Key::new(hmac::HMAC_SHA256, hmac::sign(&key, b"aylis refresh token").as_ref());
        Self { key, refresh_key, issuer: issuer.trim().to_string(), lifetime: u64::from(lifetime_ms / 1000).max(1), session_lifetime: u64::from(session_ms.max(1000)) }
    }

    fn sign_at(&self, user: &ApiUser, session: Option<&str>, now: u64) -> String {
        let mut claims: Map<String, Value> = user.claims.iter().filter(|(k, _)| !RESERVED.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        claims.insert("sub".into(), json!(user.id));
        claims.insert("permissions".into(), json!(user.permissions));
        claims.insert("iat".into(), json!(now));
        claims.insert("exp".into(), json!(now + self.lifetime));
        if !self.issuer.is_empty() {
            claims.insert("iss".into(), json!(self.issuer));
        }
        if let Some(id) = session {
            claims.insert("sid".into(), json!(id));
        }
        let text = format!("{}.{}", URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT"}"#), URL_SAFE_NO_PAD.encode(Value::Object(claims).to_string()));
        let mark = hmac::sign(&self.key, text.as_bytes());
        format!("{text}.{}", URL_SAFE_NO_PAD.encode(mark.as_ref()))
    }

    /// O usuário do token e a sessão dele; `None` se a assinatura, o algoritmo, a validade ou o emissor não
    /// conferem (o motivo não vai a quem chama).
    pub fn verify(&self, token: &str) -> Option<(ApiUser, Option<String>)> {
        self.verify_at(token, now())
    }

    fn verify_at(&self, token: &str, now: u64) -> Option<(ApiUser, Option<String>)> {
        let (text, mark) = token.rsplit_once('.')?;
        let (head, body) = text.split_once('.')?;
        // A assinatura antes de tudo, em tempo constante.
        hmac::verify(&self.key, text.as_bytes(), &URL_SAFE_NO_PAD.decode(mark).ok()?).ok()?;
        let read = |part: &str| -> Option<Value> { serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).ok()?).ok() };
        if read(head)?["alg"] != "HS256" {
            return None;
        }
        let Value::Object(mut claims) = read(body)? else { return None };
        if claims.get("exp")?.as_u64()? <= now || claims.get("nbf").is_some_and(|v| v.as_u64().is_none_or(|n| n > now)) {
            return None;
        }
        if !self.issuer.is_empty() && claims.get("iss").and_then(Value::as_str) != Some(&self.issuer) {
            return None;
        }
        let id = claims.get("sub")?.as_str()?.to_string();
        let permissions = claims.get("permissions").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        // Um `sid` que não é texto não pode virar um token sem sessão.
        let session = match claims.get("sid") {
            None => None,
            Some(v) => Some(v.as_str()?.to_string()),
        };
        claims.retain(|k, _| !RESERVED.contains(&k.as_str()));
        Some((ApiUser { id, permissions, claims }, session))
    }
}

/// Quando um token já conferido vence, em segundos desde 1970; `None`: não é um JWT.
pub(crate) fn expiry(token: &str) -> Option<u64> {
    let body = URL_SAFE_NO_PAD.decode(token.split('.').nth(1)?).ok()?;
    serde_json::from_slice::<Value>(&body).ok()?["exp"].as_f64().map(|t| t as u64)
}

impl TokenMaker for Signer {
    fn access(&self, user: &ApiUser, session: Option<&str>) -> String {
        self.sign_at(user, session, now())
    }

    fn refresh(&self, session: &str, counter: u64) -> String {
        let text = format!("{session}.{counter}");
        let mark = hmac::sign(&self.refresh_key, text.as_bytes());
        format!("{text}.{}", URL_SAFE_NO_PAD.encode(mark.as_ref()))
    }

    fn read_refresh(&self, token: &str) -> Option<(String, u64)> {
        let (text, mark) = token.rsplit_once('.')?;
        hmac::verify(&self.refresh_key, text.as_bytes(), &URL_SAFE_NO_PAD.decode(mark).ok()?).ok()?;
        let (session, counter) = text.split_once('.')?;
        Some((session.to_string(), counter.parse().ok()?))
    }

    fn new_id(&self) -> Result<String, ApiError> {
        let mut bytes = [0u8; 18];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut bytes).map_err(|_| ApiError::internal("o sistema não deu números aleatórios para a sessão"))?;
        Ok(URL_SAFE_NO_PAD.encode(bytes))
    }

    fn lifetime(&self) -> u64 {
        self.lifetime
    }

    fn session_lifetime(&self) -> u64 {
        self.session_lifetime
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signer() -> Signer {
        Signer::new(&[7; 32], "loja", 60_000, 60_000)
    }

    #[test]
    fn a_token_comes_back_with_the_same_user() {
        let user = ApiUser::new("ana", &["clientes.ler"]).with("empresa", 3).with("exp", 9_999_999_999u64);
        let token = signer().sign_at(&user, None, 1000);
        let (back, _) = signer().verify_at(&token, 1059).unwrap();
        assert_eq!((back.id.as_str(), back.can("clientes.ler")), ("ana", true));
        assert_eq!(back.claims["empresa"], 3);
        assert!(!back.claims.contains_key("exp"), "o dado do app não estica a validade");
        assert!(signer().verify_at(&token, 1060).is_none(), "vencido");
    }

    #[test]
    fn forged_tokens_are_refused() {
        let s = signer();
        let token = s.sign_at(&ApiUser::new("ana", &[]), None, 1000);
        assert!(Signer::new(&[8; 32], "loja", 60_000, 60_000).verify_at(&token, 1001).is_none(), "outro segredo");
        assert!(Signer::new(&[7; 32], "outra", 60_000, 60_000).verify_at(&token, 1001).is_none(), "outro emissor");
        let parts: Vec<&str> = token.split('.').collect();
        let body = URL_SAFE_NO_PAD.encode(r#"{"sub":"admin","exp":9999999999,"iss":"loja"}"#);
        assert!(s.verify_at(&format!("{}.{body}.{}", parts[0], parts[2]), 1001).is_none(), "corpo trocado");
        let none = URL_SAFE_NO_PAD.encode(r#"{"alg":"none"}"#);
        assert!(s.verify_at(&format!("{none}.{body}."), 1001).is_none(), "alg none");
        for junk in ["", ".", "..", "a.b.c"] {
            assert!(s.verify_at(junk, 1001).is_none());
        }
    }
}
