//! Quem chama: vários modos ao mesmo tempo, as sessões (renovar, sair, o token copiado) e os tokens
//! de um provedor externo, com um provedor de mentira em 127.0.0.1.
#![cfg(feature = "server")]

mod support;

use std::time::Duration;

use aylis_api::{ApiContext, ApiCredentials, ApiError, ApiResponse, ApiUser, register_auth, register_route};
use aylis_core::Ui;
use serde_json::{Value, json};
use support::{Reply, new_ui, send, start};

fn get(port: u16, token: &str) -> u16 {
    send(port, "GET", "/eu", &[("Authorization", &format!("Bearer {token}"))], "").status
}

fn load(server: Value, others: Value) -> Ui {
    let mut props = json!({ "class": "ApiServer", "name": "apiServer", "port": 0, "base_path": "/api", "log": false });
    for (k, v) in server.as_object().unwrap() {
        props[k] = v.clone();
    }
    let mut children = vec![
        props,
        json!({ "class": "ApiModule", "name": "modConta", "children": [
            { "class": "ApiRoute", "name": "rotEntrar", "methods": "post", "path": "/entrar", "access": "public", "handler": "entrar" },
            { "class": "ApiRoute", "name": "rotRenovar", "methods": "post", "path": "/renovar", "access": "public", "handler": "renovar", "params": [{ "name": "token", "place": "body", "required": true }] },
            { "class": "ApiRoute", "name": "rotSair", "methods": "post", "path": "/sair", "handler": "sair" },
            { "class": "ApiRoute", "name": "rotSairTudo", "methods": "post", "path": "/sair-de-tudo", "handler": "sair_de_tudo" },
            { "class": "ApiRoute", "name": "rotEu", "path": "/eu", "handler": "eu" },
            { "class": "ApiRoute", "name": "rotGravar", "path": "/gravar", "handler": "eu", "permission": ["gravar"] } ] }),
    ];
    children.extend(others.as_array().unwrap().iter().cloned());
    let layout = json!({ "aylis": 1, "root": { "class": "DataModule", "name": "dmApi", "children": children } });
    let mut ui = new_ui();
    register_route(&mut ui, "dmApi.entrar", |_, ctx| Ok(ApiResponse::json(&ctx.open_session(&ApiUser::new("ana", &["gravar"]))?)));
    register_route(&mut ui, "dmApi.renovar", |r, ctx| {
        // O usuário relido: a permissão de gravar foi tirada depois que ele entrou.
        let tokens = ctx.renew_session(&r.required::<String>("token")?, |user| if user.id == "bloqueado" { Err(ApiError::forbidden()) } else { Ok(ApiUser::new(user.id, &[])) })?;
        Ok(ApiResponse::json(&tokens))
    });
    register_route(&mut ui, "dmApi.sair", |_, ctx| ctx.close_session().map(|()| ApiResponse::no_content()));
    register_route(&mut ui, "dmApi.sair_de_tudo", |_, ctx| ctx.close_user_sessions(&ctx.user()?.id).map(|()| ApiResponse::no_content()));
    register_route(&mut ui, "dmApi.eu", |_, ctx| Ok(ApiResponse::json(&json!({ "user": ctx.user()?.id, "permissions": ctx.user()?.permissions, "session": ctx.session().is_some(), "email": ctx.user()?.claims.get("email") }))));
    aylis_json::load(&mut ui, &layout.to_string(), None).unwrap();
    ui
}

fn renew(port: u16, token: &str) -> Reply {
    send(port, "POST", "/renovar", &[], &json!({ "token": token }).to_string())
}

#[test]
fn a_session_is_renewed_and_closed() {
    let mut ui = load(json!({}), json!([]));
    let port = start(&mut ui).unwrap();
    let first = send(port, "POST", "/entrar", &[], "");
    let (access, refresh) = (first.text("access_token"), first.text("refresh_token"));
    assert_eq!((first.text("token_type").as_str(), first.json()["expires_in"].as_u64()), ("Bearer", Some(3600)));
    assert_eq!(get(port, &access), 200);
    assert_eq!(get(port, &refresh), 401, "o de renovação não serve de acesso");
    assert_eq!(renew(port, &access).status, 401, "nem o contrário");
    for forged in ["", "a.b.c", &refresh.replace(".1.", ".2."), &format!("{refresh}x")] {
        assert_ne!(renew(port, forged).status, 200, "{forged}");
    }

    let second = renew(port, &refresh);
    assert_eq!(second.status, 200, "{}", second.body);
    let bearer = format!("Bearer {}", second.text("access_token"));
    assert_eq!(send(port, "GET", "/gravar", &[("Authorization", &format!("Bearer {access}"))], "").status, 200);
    assert_eq!(send(port, "GET", "/gravar", &[("Authorization", &bearer)], "").status, 403, "a permissão tirada saiu na renovação");

    // Duas abas com o mesmo token, quase juntas: as duas seguem, com o mesmo token novo.
    let again = renew(port, &refresh);
    assert_eq!(again.text("refresh_token"), second.text("refresh_token"));

    // Sair vale na hora, para o de acesso e o de renovação.
    assert_eq!(send(port, "POST", "/sair", &[("Authorization", &bearer)], "").status, 204);
    assert_eq!(get(port, &access), 401);
    assert_eq!(renew(port, &second.text("refresh_token")).status, 401);
}

#[test]
fn a_stolen_refresh_token_closes_the_session() {
    let mut ui = load(json!({}), json!([]));
    let port = start(&mut ui).unwrap();
    let one = send(port, "POST", "/entrar", &[], "");
    let other = send(port, "POST", "/entrar", &[], "");
    let two = renew(port, &one.text("refresh_token"));
    let three = renew(port, &two.text("refresh_token"));
    assert_eq!(get(port, &three.text("access_token")), 200);
    // Dois atrás do atual: não é a outra aba, é uma cópia.
    assert_eq!(renew(port, &one.text("refresh_token")).status, 401);
    assert_eq!(get(port, &three.text("access_token")), 401);
    assert_eq!(renew(port, &three.text("refresh_token")).status, 401);
    assert_eq!(get(port, &other.text("access_token")), 200, "a outra sessão dela segue");
    // Trocar a senha derruba todas.
    let last = send(port, "POST", "/entrar", &[], "");
    assert_eq!(send(port, "POST", "/sair-de-tudo", &[("Authorization", &format!("Bearer {}", last.text("access_token")))], "").status, 204);
    assert_eq!((get(port, &other.text("access_token")), get(port, &last.text("access_token"))), (401, 401));
}

/// Muitos pedidos renovando o mesmo token ao mesmo tempo: um só avança o número.
#[test]
fn renewing_at_the_same_time_gives_one_new_token() {
    let mut ui = load(json!({}), json!([]));
    let port = start(&mut ui).unwrap();
    let token = send(port, "POST", "/entrar", &[], "").text("refresh_token");
    let found: Vec<String> = std::thread::scope(|s| (0..16).map(|_| s.spawn(|| renew(port, &token).text("refresh_token"))).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect());
    assert!(found.iter().all(|t| *t == found[0] && *t != token), "{found:?}");
}

#[test]
fn a_session_ends_without_renewing() {
    let mut ui = load(json!({ "session_lifetime": 1000 }), json!([]));
    let port = start(&mut ui).unwrap();
    let r = send(port, "POST", "/entrar", &[], "");
    assert_eq!(get(port, &r.text("access_token")), 200);
    std::thread::sleep(Duration::from_millis(1100));
    assert_eq!(get(port, &r.text("access_token")), 401);
    assert_eq!(renew(port, &r.text("refresh_token")).status, 401);
}

#[test]
fn people_and_systems_use_the_same_api() {
    let mut ui = load(json!({ "auth": ["jwt", "api_key", "basic"], "auth_handler": "conferir" }), json!([]));
    assert!(start(&mut ui).unwrap_err().contains("auth_handler"));
    register_auth(&mut ui, "dmApi.conferir", |c: &ApiCredentials, _: &ApiContext| match c {
        ApiCredentials::Token(user) => Ok(user.clone()),
        ApiCredentials::ApiKey(k) if k == "abc" => Ok(ApiUser::new("sistema", &[])),
        ApiCredentials::Basic { user, password } if user == "ana" && password == "a:b" => Ok(ApiUser::new("ana", &[])),
        _ => Err(ApiError::unauthorized()),
    });
    let id = ui.find("apiServer").unwrap();
    ui.set_prop(id, "active", false).unwrap();
    let port = start(&mut ui).unwrap();
    let token = format!("Bearer {}", send(port, "POST", "/entrar", &[], "").text("access_token"));
    let who = |headers: &[(&str, &str)]| {
        let r = send(port, "GET", "/eu", headers, "");
        (r.status, r.json()["user"].as_str().unwrap_or_default().to_string())
    };
    assert_eq!(who(&[("Authorization", &token)]), (200, "ana".into()));
    assert_eq!(who(&[("X-Api-Key", "abc")]), (200, "sistema".into()));
    assert_eq!(who(&[("Authorization", "Basic YW5hOmE6Yg==")]), (200, "ana".into()));
    for wrong in [vec![], vec![("X-Api-Key", "abd")], vec![("Authorization", "Bearer x.y.z")], vec![("Authorization", "Basic YW5hOng=")]] {
        assert_eq!(who(&wrong).0, 401, "{wrong:?}");
    }
    // Um modo que o servidor não ligou não entra.
    ui.set_prop(id, "auth", "jwt").unwrap();
    let port = start(&mut ui).unwrap();
    assert_eq!(send(port, "GET", "/eu", &[("X-Api-Key", "abc")], "").status, 401);
}

#[cfg(feature = "openid")]
mod openid {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use ring::rand::SystemRandom;
    use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};

    use super::*;

    fn new_key() -> EcdsaKeyPair {
        let random = SystemRandom::new();
        let text = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &random).unwrap();
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, text.as_ref(), &random).unwrap()
    }

    fn jwk(key: &EcdsaKeyPair, id: &str) -> Value {
        let point = key.public_key().as_ref();
        json!({ "kty": "EC", "crv": "P-256", "alg": "ES256", "use": "sig", "kid": id, "x": URL_SAFE_NO_PAD.encode(&point[1..33]), "y": URL_SAFE_NO_PAD.encode(&point[33..]) })
    }

    fn sign(key: &EcdsaKeyPair, id: &str, claims: &Value) -> String {
        let text = format!("{}.{}", URL_SAFE_NO_PAD.encode(json!({ "alg": "ES256", "kid": id }).to_string()), URL_SAFE_NO_PAD.encode(claims.to_string()));
        format!("{text}.{}", URL_SAFE_NO_PAD.encode(key.sign(&SystemRandom::new(), text.as_bytes()).unwrap()))
    }

    /// Um provedor de mentira: publica o endereço das chaves e as chaves, e conta as visitas.
    struct Provider {
        url: String,
        keys: Arc<Mutex<Vec<Value>>>,
        visits: Arc<AtomicUsize>,
    }

    impl Provider {
        fn start(keys: Vec<Value>) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}", listener.local_addr().unwrap());
            let this = Self { url: url.clone(), keys: Arc::new(Mutex::new(keys)), visits: Arc::default() };
            let (keys, visits) = (this.keys.clone(), this.visits.clone());
            std::thread::spawn(move || {
                for s in listener.incoming() {
                    let mut s = s.unwrap();
                    let mut asked = [0; 4096];
                    let n = s.read(&mut asked).unwrap_or(0);
                    let asked = String::from_utf8_lossy(&asked[..n]).into_owned();
                    let body = if asked.starts_with("GET /.well-known/openid-configuration ") {
                        visits.fetch_add(1, Ordering::SeqCst);
                        json!({ "issuer": url, "jwks_uri": format!("{url}/chaves") })
                    } else {
                        json!({ "keys": *keys.lock().unwrap() })
                    }
                    .to_string();
                    let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes());
                }
            });
            this
        }

        fn claims(&self) -> Value {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
            json!({ "iss": self.url, "aud": "meu-app", "sub": "ana", "exp": now + 600, "iat": now, "roles": ["gravar"], "email": "ana@exemplo.com" })
        }
    }

    fn component(url: &str) -> Value {
        json!({ "class": "ApiOpenId", "name": "oidTeste", "issuer": url, "audience": ["meu-app"], "permissions_claim": "roles", "user_prefix": "teste:" })
    }

    #[test]
    fn a_token_from_the_provider_enters() {
        let key = new_key();
        let provider = Provider::start(vec![jwk(&key, "k1")]);
        let mut ui = load(json!({ "auth": ["jwt"] }), json!([component(&provider.url)]));
        let port = start(&mut ui).unwrap();
        let token = format!("Bearer {}", sign(&key, "k1", &provider.claims()));
        let r = send(port, "GET", "/gravar", &[("Authorization", &token)], "");
        // O `ana` do provedor não é a `ana` da casa.
        assert_eq!((r.status, r.json()), (200, json!({ "user": "teste:ana", "permissions": ["gravar"], "session": false, "email": "ana@exemplo.com" })));
        // E o token da casa segue valendo.
        assert_eq!(get(port, &send(port, "POST", "/entrar", &[], "").text("access_token")), 200);

        let with = |change: Value| {
            let mut c = provider.claims();
            for (k, v) in change.as_object().unwrap() {
                c[k] = v.clone();
            }
            c
        };
        for wrong in [json!({ "aud": "outro" }), json!({ "exp": 1000 }), json!({ "iss": "https://outro.exemplo" })] {
            assert_eq!(get(port, &sign(&key, "k1", &with(wrong.clone()))), 401, "{wrong}");
        }
        assert_eq!(get(port, &sign(&new_key(), "k1", &provider.claims())), 401, "assinado por outro");
        // Muitas chaves inventadas não viram muitas visitas ao provedor.
        for i in 0..20 {
            assert_eq!(get(port, &sign(&new_key(), &format!("falsa{i}"), &provider.claims())), 401);
        }
        assert_eq!(provider.visits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn the_app_decides_what_the_provider_user_can() {
        let key = new_key();
        let provider = Provider::start(vec![jwk(&key, "k1")]);
        let mut ui = load(json!({ "auth": [], "auth_handler": "conferir" }), json!([component(&provider.url)]));
        register_auth(&mut ui, "dmApi.conferir", |c: &ApiCredentials, _: &ApiContext| match c {
            ApiCredentials::OpenId { provider, user } if provider == "oidTeste" && user.claims["email"] == "ana@exemplo.com" => Ok(ApiUser::new("7", &[])),
            _ => Err(ApiError::forbidden()),
        });
        let port = start(&mut ui).unwrap();
        let r = send(port, "GET", "/eu", &[("Authorization", &format!("Bearer {}", sign(&key, "k1", &provider.claims())))], "");
        assert_eq!((r.status, r.json()["user"].as_str()), (200, Some("7")));
        let mut other = provider.claims();
        other["email"] = json!("x@exemplo.com");
        assert_eq!(get(port, &sign(&key, "k1", &other)), 403);
    }

    #[test]
    fn many_at_once_ask_for_the_keys_only_once() {
        let key = new_key();
        let provider = Provider::start(vec![jwk(&key, "k1")]);
        let mut ui = load(json!({}), json!([component(&provider.url)]));
        let port = start(&mut ui).unwrap();
        let token = sign(&key, "k1", &provider.claims());
        std::thread::scope(|s| (0..32).for_each(|_| drop(s.spawn(|| assert_eq!(get(port, &token), 200)))));
        assert_eq!(provider.visits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_provider_out_of_the_air_and_a_wrong_register() {
        let mut ui = load(json!({}), json!([component("http://127.0.0.1:1")]));
        let port = start(&mut ui).unwrap();
        let key = new_key();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        assert_eq!(get(port, &sign(&key, "k", &json!({ "iss": "http://127.0.0.1:1", "aud": "meu-app", "sub": "x", "exp": now + 60 }))), 503, "não é culpa de quem chama");

        for (change, text) in [(json!({ "audience": "" }), "audience"), (json!({ "issuer": "http://login.exemplo" }), "issuer"), (json!({ "issuer": "http://localhost@login.exemplo" }), "issuer"), (json!({ "user_prefix": "" }), "user_prefix")] {
            let mut c = component("https://login.exemplo");
            for (k, v) in change.as_object().unwrap() {
                c[k] = v.clone();
            }
            let found = start(&mut load(json!({}), json!([c]))).unwrap_err();
            assert!(found.contains(text), "esperado {text}: {found}");
        }
        assert!(start(&mut load(json!({ "auth": [] }), json!([]))).unwrap_err().contains("ApiOpenId"));
    }
}
