//! Os tokens de um provedor OpenID Connect (Google, Microsoft Entra, Keycloak, Auth0): o endereço
//! das chaves vem do próprio provedor, e a assinatura, o emissor, o público e a validade são
//! conferidos aqui.

use std::io::Read;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use aylis_core::stderr_line;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::signature::{self, RsaPublicKeyComponents, UnparsedPublicKey};
use serde_json::{Map, Value};

use crate::model::{Provider, is_safe_url};
use crate::{ApiError, ApiUser};

/// De quanto em quanto tempo as chaves são relidas: uma que o provedor tirou deixa de valer.
const FRESH: Duration = Duration::from_secs(3600);
/// Com o provedor fora do ar, por quanto tempo as chaves antigas ainda servem.
const STALE: Duration = Duration::from_secs(24 * 3600);
/// O intervalo entre duas buscas: um token inventado, com uma chave que não existe, não vira uma
/// enxurrada de pedidos ao provedor.
const RETRY: Duration = Duration::from_secs(30);
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);
/// O maior documento aceito do provedor.
const MAX_DOCUMENT: u64 = 1024 * 1024;
/// Quanto o relógio daqui pode diferir do dele, em segundos.
const LEEWAY: u64 = 60;
/// Os campos que o token usa para si: não vão para o `claims` do usuário.
const OWN: &[&str] = &["iss", "aud", "exp", "nbf", "iat", "sub", "jti", "nonce", "at_hash", "c_hash", "azp"];

/// Um provedor ligado.
pub(crate) struct OpenId {
    pub name: String,
    issuer: String,
    audiences: Vec<String>,
    /// O caminho do campo das permissões (`realm_access.roles`).
    permissions: Vec<String>,
    prefix: String,
    keys: RwLock<Option<Arc<Keys>>>,
    /// A última busca; a trava deixa uma por vez.
    last_fetch: tokio::sync::Mutex<Option<Instant>>,
}

struct Keys {
    at: Instant,
    list: Vec<Key>,
}

struct Key {
    id: Option<String>,
    /// Só para este algoritmo, se o provedor disser.
    algorithm: Option<String>,
    public: Public,
}

enum Public {
    Rsa { n: Vec<u8>, e: Vec<u8> },
    /// A curva (`P-256`) e o ponto, como o `ring` o lê.
    Ec(String, Vec<u8>),
    Ed25519(Vec<u8>),
}

/// Um token aberto, ainda sem conferir a assinatura.
struct Token<'a> {
    /// O que foi assinado.
    text: &'a str,
    mark: Vec<u8>,
    algorithm: String,
    key: Option<String>,
    claims: Map<String, Value>,
}

impl<'a> Token<'a> {
    fn read(token: &'a str) -> Option<Self> {
        let (text, mark) = token.rsplit_once('.')?;
        let (head, body) = text.split_once('.')?;
        let json = |part: &str| -> Option<Map<String, Value>> { serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).ok()?).ok() };
        let head = json(head)?;
        // Uma extensão obrigatória que não entendemos: a norma manda recusar.
        if head.contains_key("crit") {
            return None;
        }
        Some(Self { text, mark: URL_SAFE_NO_PAD.decode(mark).ok()?, algorithm: head.get("alg")?.as_str()?.into(), key: head.get("kid").and_then(Value::as_str).map(str::to_string), claims: json(body)? })
    }
}

/// O emissor que um token diz ter, sem conferir nada: só para saber quem o confere.
pub(crate) fn issuer_of(token: &str) -> Option<String> {
    Token::read(token)?.claims.get("iss")?.as_str().map(str::to_string)
}

impl OpenId {
    pub fn new(p: &Provider) -> Self {
        Self {
            name: p.name.clone(),
            issuer: p.issuer.trim().to_string(),
            audiences: p.audiences(),
            permissions: p.permissions_claim.trim().split('.').filter(|c| !c.is_empty()).map(str::to_string).collect(),
            prefix: p.user_prefix.trim().to_string(),
            keys: RwLock::default(),
            last_fetch: tokio::sync::Mutex::default(),
        }
    }

    /// O `iss` precisa ser exatamente o do provedor; só a barra no fim é perdoada (o Auth0 a põe).
    pub fn issued(&self, issuer: &str) -> bool {
        issuer.trim_end_matches('/') == self.issuer.trim_end_matches('/')
    }

    /// O usuário do token; `None` se algo não confere. O erro é o provedor que não responde.
    pub async fn verify(self: &Arc<Self>, token: &str) -> Result<Option<ApiUser>, ApiError> {
        let Some(token) = Token::read(token) else { return Ok(None) };
        // O que não custa nada antes: um token de outro não chega a fazer buscar chaves.
        if !self.accepts(&token.claims, now()) {
            return Ok(None);
        }
        let good = |keys: &Keys| keys.list.iter().any(|k| k.fits(&token) && k.signed(&token));
        let known = |keys: &Keys| keys.list.iter().any(|k| k.fits(&token));
        if let Some(keys) = self.current().filter(|k| known(k)) {
            if keys.at.elapsed() > FRESH {
                // Relê sem fazer este pedido esperar.
                let this = self.clone();
                tokio::spawn(async move { this.refresh().await });
            }
            return Ok(good(&keys).then(|| self.user(token.claims)));
        }
        self.refresh().await;
        match self.current() {
            Some(keys) => Ok(good(&keys).then(|| self.user(token.claims))),
            None => Err(ApiError::unavailable(format!("{}: sem as chaves do provedor {}", self.name, self.issuer))),
        }
    }

    fn accepts(&self, claims: &Map<String, Value>, now: u64) -> bool {
        // A hora pode vir com casas decimais.
        let time = |name: &str| claims.get(name).and_then(Value::as_f64);
        let audience = match claims.get("aud") {
            Some(Value::String(a)) => self.audiences.contains(a),
            Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).any(|a| self.audiences.iter().any(|o| o == a)),
            _ => false,
        };
        claims.get("iss").and_then(Value::as_str).is_some_and(|i| self.issued(i))
            && audience
            && claims.get("sub").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
            && time("exp").is_some_and(|t| t + LEEWAY as f64 > now as f64)
            && (!claims.contains_key("nbf") || time("nbf").is_some_and(|t| t <= (now + LEEWAY) as f64))
    }

    fn user(&self, mut claims: Map<String, Value>) -> ApiUser {
        let mut found = claims.get(self.permissions.first().map_or("", String::as_str));
        for step in self.permissions.iter().skip(1) {
            found = found.and_then(|v| v.get(step));
        }
        // Uma lista ou um texto separado por espaços (o `scope` do OAuth).
        let permissions = match found {
            Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).map(str::to_string).collect(),
            Some(Value::String(s)) => s.split_whitespace().map(str::to_string).collect(),
            _ => Vec::new(),
        };
        let id = format!("{}{}", self.prefix, claims.get("sub").and_then(Value::as_str).unwrap_or_default());
        claims.retain(|k, _| !OWN.contains(&k.as_str()));
        ApiUser { id, permissions, claims }
    }

    /// As chaves que ainda valem.
    fn current(&self) -> Option<Arc<Keys>> {
        self.keys.read().unwrap_or_else(|e| e.into_inner()).clone().filter(|k| k.at.elapsed() < STALE)
    }

    /// Busca as chaves, uma busca por vez; quem espera usa o que a outra trouxe.
    async fn refresh(self: &Arc<Self>) {
        let mut last = self.last_fetch.lock().await;
        if last.is_some_and(|t| t.elapsed() < RETRY) {
            return;
        }
        let this = self.clone();
        let found = tokio::task::spawn_blocking(move || fetch(&this.issuer, |i| this.issued(i))).await.unwrap_or_else(|e| Err(e.to_string()));
        *last = Some(Instant::now());
        match found {
            Ok(list) => *self.keys.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(Keys { at: Instant::now(), list })),
            Err(e) => stderr_line!("API: {}: não consegui ler as chaves de {}: {e}", self.name, self.issuer),
        }
    }
}

/// As chaves de assinatura do provedor, pelo endereço que ele publica.
fn fetch(issuer: &str, issued: impl Fn(&str) -> bool) -> Result<Vec<Key>, String> {
    let about = document(&format!("{}/.well-known/openid-configuration", issuer.trim_end_matches('/')))?;
    if !about["issuer"].as_str().is_some_and(issued) {
        return Err(format!("o provedor diz ser {}", about["issuer"]));
    }
    let address = about["jwks_uri"].as_str().unwrap_or_default();
    if !is_safe_url(address) {
        return Err(format!("endereço de chaves inválido: '{address}'"));
    }
    let keys: Vec<Key> = document(address)?["keys"].as_array().into_iter().flatten().filter_map(Key::read).collect();
    if keys.is_empty() { Err("nenhuma chave que sirva".into()) } else { Ok(keys) }
}

fn document(url: &str) -> Result<Value, String> {
    // Um redirecionamento levaria a outro lugar, que ninguém configurou.
    let config = ureq::Agent::config_builder().timeout_global(Some(FETCH_TIMEOUT)).max_redirects(0);
    // As raízes do sistema, como no `HttpClient`: numa empresa, a do proxy está lá.
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    let config = config.tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build());
    let agent: ureq::Agent = config.build().into();
    let mut reply = agent.get(url).call().map_err(|e| format!("{url}: {e}"))?;
    if reply.status() != 200 {
        return Err(format!("{url}: {}", reply.status()));
    }
    let mut body = Vec::new();
    reply.body_mut().as_reader().take(MAX_DOCUMENT + 1).read_to_end(&mut body).map_err(|e| format!("{url}: {e}"))?;
    if body.len() as u64 > MAX_DOCUMENT {
        return Err(format!("{url}: resposta grande demais"));
    }
    serde_json::from_slice(&body).map_err(|e| format!("{url}: {e}"))
}

impl Key {
    /// `None`: de outro uso ou de um tipo que não conferimos.
    fn read(jwk: &Value) -> Option<Self> {
        let text = |name: &str| jwk[name].as_str();
        let bytes = |name: &str| URL_SAFE_NO_PAD.decode(text(name)?.trim_end_matches('=')).ok();
        if text("use").is_some_and(|u| u != "sig") {
            return None;
        }
        let public = match text("kty")? {
            "RSA" => Public::Rsa { n: bytes("n")?, e: bytes("e")? },
            "EC" => Public::Ec(text("crv")?.into(), [vec![4], bytes("x")?, bytes("y")?].concat()),
            "OKP" if text("crv") == Some("Ed25519") => Public::Ed25519(bytes("x")?),
            _ => return None,
        };
        Some(Self { id: text("kid").map(str::to_string), algorithm: text("alg").map(str::to_string), public })
    }

    /// A chave é a que o token diz. Sem o `kid` no token, qualquer uma pode ser.
    fn fits(&self, token: &Token) -> bool {
        token.key.as_ref().is_none_or(|k| self.id.as_ref() == Some(k)) && self.algorithm.as_ref().is_none_or(|a| *a == token.algorithm)
    }

    /// A assinatura confere. O tipo da chave manda no algoritmo, e não o token: uma chave pública não
    /// serve de segredo de um HS256, e o `none` não existe.
    fn signed(&self, token: &Token) -> bool {
        let text = token.text.as_bytes();
        match &self.public {
            Public::Rsa { n, e } => {
                let how = match token.algorithm.as_str() {
                    "RS256" => &signature::RSA_PKCS1_2048_8192_SHA256,
                    "RS384" => &signature::RSA_PKCS1_2048_8192_SHA384,
                    "RS512" => &signature::RSA_PKCS1_2048_8192_SHA512,
                    "PS256" => &signature::RSA_PSS_2048_8192_SHA256,
                    "PS384" => &signature::RSA_PSS_2048_8192_SHA384,
                    "PS512" => &signature::RSA_PSS_2048_8192_SHA512,
                    _ => return false,
                };
                RsaPublicKeyComponents { n, e }.verify(how, text, &token.mark).is_ok()
            }
            Public::Ec(curve, point) => {
                let how = match (token.algorithm.as_str(), curve.as_str()) {
                    ("ES256", "P-256") => &signature::ECDSA_P256_SHA256_FIXED,
                    ("ES384", "P-384") => &signature::ECDSA_P384_SHA384_FIXED,
                    _ => return false,
                };
                UnparsedPublicKey::new(how, point).verify(text, &token.mark).is_ok()
            }
            Public::Ed25519(point) => matches!(token.algorithm.as_str(), "EdDSA" | "Ed25519") && UnparsedPublicKey::new(&signature::ED25519, point).verify(text, &token.mark).is_ok(),
        }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// O exemplo de RS256 da própria norma (RFC 7515, A.2).
    #[test]
    fn the_rs256_example_of_the_standard() {
        let key = json!({ "kty": "RSA", "e": "AQAB", "n": "ofgWCuLjybRlzo0tZWJjNiuSfb4p4fAkd_wWJcyQoTbji9k0l8W26mPddxHmfHQp-Vaw-4qPCJrcS2mJPMEzP1Pt0Bm4d4QlL-yRT-SFd2lZS-pCgNMsD1W_YpRPEwOWvG6b32690r2jZ47soMZo9wGzjb_7OMg0LOL-bSf63kpaSHSXndS5z5rexMdbBYUsLA9e-KXBdQOS-UTo7WTBEMa2R2CapHg665xsmtdVMTBQY4uDZlxvb3qCo5ZwKh9kG4LT6_I5IhlJH7aGhyxXFvUK-DWNmoudF8NAco9_h9iaGNj8q2ethFkMLs91kzk2PAcDTW9gb54h4FRWyuXpoQ" });
        let text = "eyJhbGciOiJSUzI1NiJ9.eyJpc3MiOiJqb2UiLA0KICJleHAiOjEzMDA4MTkzODAsDQogImh0dHA6Ly9leGFtcGxlLmNvbS9pc19yb290Ijp0cnVlfQ.cC4hiUPoj9Eetdgtv3hF80EGrhuB__dzERat0XF9g2VtQgr9PJbu3XOiZj5RZmh7AAuHIm4Bh-0Qc_lF5YKt_O8W2Fp5jujGbds9uJdbF9CUAr7t1dnZcAcQjbKBYNX4BAynRFdiuB--f_nZLgrnbyTyWzO75vRK5h6xBArLIARNPvkSjtQBMHlb1L07Qe7K0GarZRmB_eSN9383LcOLn6_dO--xi12jzDwusC-eOkHWEsqtFZESc6BfI7noOPqvhJ1phCnvWh6IeYI2w9QOYEUipUTI8np6LbgGY9Fs98rqVt5AXLIhWkWywlVmtVrBp0igcN_IoypGlUPQGe77Rw";
        let key = Key::read(&key).unwrap();
        let mut token = Token::read(text).unwrap();
        assert!(key.fits(&token) && key.signed(&token));
        // O mesmo, dizendo outro algoritmo: a chave pública não vira segredo de um HS256.
        for other in ["HS256", "none", "ES256", "PS256"] {
            token.algorithm = other.into();
            assert!(!key.signed(&token), "{other}");
        }
    }

    #[test]
    fn who_the_token_is_for_and_until_when() {
        let p = Provider { name: "oidTeste".into(), issuer: "https://login.exemplo".into(), audience: "meu-app; outro".into(), permissions_claim: "realm_access.roles".into(), user_prefix: "teste:".into(), ..Default::default() };
        let o = OpenId::new(&p);
        let base = json!({ "iss": "https://login.exemplo", "aud": "meu-app", "sub": "7", "exp": 1000, "realm_access": { "roles": ["ler", "gravar"] }, "email": "a@b.c" });
        let ok = |change: Value, now: u64| {
            let mut claims = base.as_object().unwrap().clone();
            for (k, v) in change.as_object().unwrap() {
                if v.is_null() {
                    claims.remove(k);
                } else {
                    claims.insert(k.clone(), v.clone());
                }
            }
            o.accepts(&claims, now)
        };
        assert!(ok(json!({}), 900) && ok(json!({ "aud": ["x", "outro"] }), 900) && ok(json!({ "iss": "https://login.exemplo/" }), 900) && ok(json!({}), 1059));
        assert!(!ok(json!({}), 1060), "vencido, já com a folga");
        for wrong in [json!({ "aud": "outro-site" }), json!({ "aud": null }), json!({ "aud": ["x"] }), json!({ "iss": "https://login.exemplo.mal" }), json!({ "exp": null }), json!({ "exp": "1000" }), json!({ "sub": "" }), json!({ "nbf": 2000 }), json!({ "nbf": "x" })] {
            assert!(!ok(wrong.clone(), 900), "{wrong}");
        }
        let user = o.user(base.as_object().unwrap().clone());
        assert_eq!((user.id.as_str(), user.permissions, user.claims["email"].as_str()), ("teste:7", vec!["ler".to_string(), "gravar".into()], Some("a@b.c")));
        assert!(!user.claims.contains_key("aud"));
    }
}
