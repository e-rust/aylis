//! As respostas guardadas das rotas com `cache_time`, na memória desta cópia do programa. Quem chama
//! já passou pelo acesso, pela permissão e pelos limites: aqui só se evita rodar o handler de novo.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::Thread;
use std::time::{Duration, Instant};

use hyper::body::Bytes;
use serde_json::Value;
use tokio::sync::watch;

use crate::compression::{Encoding, Packed};
use crate::context::{ApiContext, ApiError, ApiRequest, ApiResponse, Source};
use crate::limits::code;
use crate::model::ApiCacheBy;

/// O nome que limpa tudo.
pub(crate) const ALL: &str = "*";
/// O que cada resposta custa além do corpo e dos cabeçalhos.
const OVERHEAD: usize = 512;
/// De quanto em quanto tempo tirar o que venceu.
const CLEAN_EVERY: Duration = Duration::from_secs(10);

/// O que uma rota guarda e por quanto tempo.
pub(crate) struct Rule {
    pub by: ApiCacheBy,
    pub time: Duration,
    /// Com os parâmetros da rota entre chaves (`cliente {id}`).
    pub names: Vec<String>,
    /// O `Cache-Control` e o `Vary` de quem recebe.
    pub control: String,
    pub vary: String,
}

impl Rule {
    /// O que distingue um pedido do outro. Entra a query inteira, e não só o que a rota declara: o
    /// handler pode ler o resto pelo `ctx.query()`.
    pub fn key(&self, route: &str, request: &ApiRequest, ctx: &ApiContext) -> String {
        let mut query: Vec<&str> = ctx.query().split('&').filter(|p| !p.is_empty()).collect();
        query.sort_unstable();
        let values = serde_json::to_vec(&request.values).unwrap_or_default();
        let who = match &ctx.user {
            // As permissões e os dados também: o handler responde conforme eles.
            Some(user) if self.by == ApiCacheBy::Caller => {
                let mut permissions: Vec<&str> = user.permissions.iter().map(String::as_str).collect();
                permissions.sort_unstable();
                code(&[user.id.as_bytes(), permissions.join(";").as_bytes(), &serde_json::to_vec(&user.claims).unwrap_or_default()])
            }
            _ => String::new(),
        };
        code(&[b"cache", route.as_bytes(), who.as_bytes(), ctx.path().as_bytes(), query.join("&").as_bytes(), &values])
    }
}

/// Os nomes com os valores deste pedido no lugar dos parâmetros.
pub(crate) fn names(patterns: &[String], request: &ApiRequest) -> Vec<String> {
    patterns
        .iter()
        .map(|p| {
            let mut out = String::new();
            let mut rest = p.as_str();
            while let Some((before, (name, after))) = rest.split_once('{').and_then(|(b, r)| Some((b, r.split_once('}')?))) {
                out.push_str(before);
                match request.values.get(name) {
                    None | Some(Value::Null) => {}
                    Some(Value::String(s)) => out.push_str(s),
                    Some(other) => out.push_str(&other.to_string()),
                }
                rest = after;
            }
            out + rest
        })
        .collect()
}

/// Uma resposta guardada.
pub(crate) struct Saved {
    headers: Vec<(String, String)>,
    body: Bytes,
    packed: Packed,
}

impl Saved {
    /// `encoding`: como compactar para quem chamou.
    pub fn response(&self, encoding: Option<Encoding>) -> ApiResponse {
        self.reply(encoding).with_header("cache-status", "Aylis; hit")
    }

    fn reply(&self, encoding: Option<Encoding>) -> ApiResponse {
        let r = ApiResponse { status: 200, headers: self.headers.clone(), body: Vec::new(), source: None };
        let encoding = encoding.filter(|_| can_pack_response(&r));
        let packed = encoding.and_then(|e| Some((self.packed[e as usize].get_or_init(|| crate::compression::pack(&self.body, e)).clone()?, e)));
        match packed {
            Some((bytes, e)) => ApiResponse { source: Some(Source::Shared(bytes)), ..as_packed(r, e) },
            None => ApiResponse { source: Some(Source::Shared(self.body.clone())), ..r },
        }
    }
}

/// O corpo desta resposta pode ir compactado.
fn can_pack_response(r: &ApiResponse) -> bool {
    let header = |name: &str| r.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str());
    // Uma parte (206) conta os bytes do original.
    r.status != 206 && r.source.is_none() && header("content-encoding").is_none() && header("content-type").is_some_and(crate::files::can_pack) && !header("cache-control").is_some_and(|v| v.contains("no-transform"))
}

/// Os cabeçalhos de um corpo compactado: é outro conteúdo, com outro `ETag`.
fn as_packed(mut r: ApiResponse, encoding: Encoding) -> ApiResponse {
    for (name, value) in &mut r.headers {
        if name.eq_ignore_ascii_case("etag") && value.ends_with('"') {
            value.insert_str(value.len() - 1, encoding.mark());
        }
    }
    r.with_header("content-encoding", encoding.name())
}

/// Compacta a resposta, se vale a pena.
pub(crate) fn pack(mut r: ApiResponse, encoding: Option<Encoding>) -> ApiResponse {
    let Some(encoding) = encoding else { return r };
    if !(200..300).contains(&r.status) || !can_pack_response(&r) {
        return r;
    }
    let Some(bytes) = crate::compression::pack(&r.body, encoding) else { return r };
    r.body = Vec::new();
    ApiResponse { source: Some(Source::Shared(bytes)), ..as_packed(r, encoding) }
}

/// Espera a resposta de quem já está rodando; some com ele se ela não serve para os outros.
pub(crate) type Waiting = watch::Receiver<Option<Arc<Saved>>>;

pub(crate) enum Found {
    Hit(Arc<Saved>),
    /// Um pedido igual está rodando.
    Wait(Waiting),
    /// Este roda e guarda.
    Lead(Fill),
    /// Não há, e este não guarda.
    Miss,
}

struct Ready {
    saved: Arc<Saved>,
    until: Instant,
    /// A vez dele em `State::used`.
    turn: u64,
    size: usize,
}

enum Content {
    Running(u64, Waiting),
    Ready(Ready),
}

struct Slot {
    names: Vec<String>,
    content: Content,
}

#[derive(Default)]
struct State {
    slots: HashMap<String, Slot>,
    /// Do usado há mais tempo ao mais recente.
    used: BTreeMap<u64, String>,
    /// As chaves de cada nome, para limpar sem percorrer tudo.
    names: HashMap<String, HashSet<String>>,
    bytes: usize,
    limit: usize,
    turn: u64,
    cleaned: Option<Instant>,
}

impl State {
    fn next(&mut self) -> u64 {
        self.turn += 1;
        self.turn
    }

    fn remove(&mut self, key: &str) {
        let Some(slot) = self.slots.remove(key) else { return };
        for name in &slot.names {
            if let Some(keys) = self.names.get_mut(name) {
                keys.remove(key);
                if keys.is_empty() {
                    self.names.remove(name);
                }
            }
        }
        if let Content::Ready(r) = slot.content {
            self.used.remove(&r.turn);
            self.bytes -= r.size;
        }
    }

    fn clean(&mut self, now: Instant) {
        if self.cleaned.is_some_and(|at| now.duration_since(at) < CLEAN_EVERY) {
            return;
        }
        self.cleaned = Some(now);
        let over: Vec<String> = self.slots.iter().filter(|(_, s)| matches!(&s.content, Content::Ready(r) if r.until <= now)).map(|(k, _)| k.clone()).collect();
        over.iter().for_each(|k| self.remove(k));
    }
}

#[derive(Default)]
pub(crate) struct Cache {
    state: Mutex<State>,
    /// Quem lê os avisos das outras cópias: com algo guardado, ele lê mais vezes.
    reader: Mutex<Option<Thread>>,
}

impl Cache {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Recomeça vazio, com esta memória.
    pub fn reset(&self, limit: usize) {
        self.clear(ALL);
        self.state().limit = limit;
    }

    pub fn set_reader(&self, reader: Option<Thread>) {
        *self.reader.lock().unwrap_or_else(|e| e.into_inner()) = reader;
    }

    /// Nada guardado: nenhum aviso de limpeza interessa.
    pub fn is_empty(&self) -> bool {
        let mut state = self.state();
        state.clean(Instant::now());
        state.slots.is_empty()
    }

    /// Tira as respostas com este nome (`*`: todas). Quem está rodando responde a quem já esperava e
    /// não guarda: ele pode ter lido antes da mudança.
    pub fn clear(&self, name: &str) {
        let mut state = self.state();
        if name == ALL {
            let (limit, turn) = (state.limit, state.turn);
            *state = State { limit, turn, ..State::default() };
            return;
        }
        for key in state.names.get(name).cloned().unwrap_or_default() {
            state.remove(&key);
        }
    }

    /// O que há para esta chave. Com `lead`, o primeiro sem resposta passa a ser quem a guarda.
    pub fn find(self: &Arc<Self>, key: &str, lead: bool, names: impl FnOnce() -> Vec<String>, time: Duration) -> Found {
        let now = Instant::now();
        let mut state = self.state();
        let turn = state.next();
        let mut hit = None;
        match state.slots.get_mut(key).map(|s| &mut s.content) {
            Some(Content::Running(_, waiting)) => return Found::Wait(waiting.clone()),
            Some(Content::Ready(r)) if r.until > now => hit = Some((r.saved.clone(), std::mem::replace(&mut r.turn, turn))),
            _ => {}
        }
        if let Some((saved, before)) = hit {
            state.used.remove(&before);
            state.used.insert(turn, key.to_string());
            return Found::Hit(saved);
        }
        if !lead {
            return Found::Miss;
        }
        state.remove(key);
        let names = names();
        for name in &names {
            state.names.entry(name.clone()).or_default().insert(key.to_string());
        }
        let (done, waiting) = watch::channel(None);
        let first = state.slots.is_empty();
        state.slots.insert(key.to_string(), Slot { names, content: Content::Running(turn, waiting) });
        drop(state);
        if first && let Some(reader) = &*self.reader.lock().unwrap_or_else(|e| e.into_inner()) {
            reader.unpark();
        }
        Found::Lead(Fill { cache: self.clone(), key: key.to_string(), id: turn, time, done })
    }

    /// Guarda, se ninguém limpou no meio e se cabe.
    fn keep(&self, key: &str, id: u64, saved: &Arc<Saved>, time: Duration) {
        let now = Instant::now();
        let mut state = self.state();
        let size = OVERHEAD + key.len() + saved.body.len() + saved.packed.iter().filter_map(|p| p.get()?.as_ref()).map(Bytes::len).sum::<usize>() + saved.headers.iter().map(|(n, v)| n.len() + v.len()).sum::<usize>();
        // Uma resposta enorme não tira todas as outras.
        if size > state.limit / 4 {
            return;
        }
        let turn = state.next();
        match state.slots.get_mut(key) {
            Some(slot) if matches!(&slot.content, Content::Running(i, _) if *i == id) => slot.content = Content::Ready(Ready { saved: saved.clone(), until: now + time, turn, size }),
            _ => return,
        }
        state.used.insert(turn, key.to_string());
        state.bytes += size;
        state.clean(now);
        while state.bytes > state.limit {
            let Some((_, oldest)) = state.used.first_key_value().map(|(t, k)| (*t, k.clone())) else { break };
            state.remove(&oldest);
        }
    }
}

/// Quem roda o handler por todos. Solto sem resposta que sirva, os que esperam rodam o deles.
pub(crate) struct Fill {
    cache: Arc<Cache>,
    key: String,
    id: u64,
    time: Duration,
    done: watch::Sender<Option<Arc<Saved>>>,
}

impl Fill {
    /// A resposta do handler com os cabeçalhos do cache; guarda a que pode ser guardada.
    pub fn finish(self, rule: &Rule, encoding: Option<Encoding>, result: Result<ApiResponse, ApiError>) -> Result<ApiResponse, ApiError> {
        let mut r = result?;
        let has = |r: &ApiResponse, name: &str| r.headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(name));
        // O que é de uma pessoa só, ou o que o handler mandou não guardar.
        let refused = has(&r, "set-cookie") || has(&r, "vary") || r.headers.iter().any(|(n, v)| n.eq_ignore_ascii_case("cache-control") && v.to_ascii_lowercase().contains("no-store"));
        if r.status != 200 || r.source.is_some() || refused {
            return Ok(r);
        }
        if !has(&r, "etag") {
            let mark = code(&[&r.body]);
            r = r.with_header("etag", format!("\"{}\"", &mark[..32]));
        }
        if !has(&r, "cache-control") {
            r = r.with_header("cache-control", rule.control.clone());
        }
        if !rule.vary.is_empty() {
            r = r.with_header("vary", rule.vary.clone());
        }
        let saved = Arc::new(Saved { headers: r.headers, body: r.body.into(), packed: Packed::default() });
        let reply = saved.reply(encoding);
        self.cache.keep(&self.key, self.id, &saved, self.time);
        let _ = self.done.send(Some(saved.clone()));
        Ok(reply.with_header("cache-status", "Aylis; fwd=miss"))
    }
}

impl Drop for Fill {
    fn drop(&mut self) {
        let mut state = self.cache.state();
        if matches!(state.slots.get(&self.key), Some(Slot { content: Content::Running(id, _), .. }) if *id == self.id) {
            state.remove(&self.key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    fn rule() -> Rule {
        Rule { by: ApiCacheBy::Caller, time: MINUTE, names: vec![], control: "private, no-cache".into(), vary: String::new() }
    }

    fn put(cache: &Arc<Cache>, key: &str, names: &[&str], body: &str, time: Duration) {
        let Found::Lead(fill) = cache.find(key, true, || names.iter().map(|n| n.to_string()).collect(), time) else { panic!("{key} já estava") };
        fill.finish(&rule(), None, Ok(ApiResponse::text(body))).unwrap();
    }

    fn get(cache: &Arc<Cache>, key: &str) -> Option<String> {
        match cache.find(key, false, Vec::new, MINUTE) {
            Found::Hit(s) => Some(String::from_utf8(s.body.to_vec()).unwrap()),
            _ => None,
        }
    }

    /// Nada sobra nos índices do que saiu.
    fn consistent(cache: &Cache) {
        let s = cache.state();
        let ready: Vec<(&String, &Ready)> = s.slots.iter().filter_map(|(k, s)| if let Content::Ready(r) = &s.content { Some((k, r)) } else { None }).collect();
        assert_eq!(s.bytes, ready.iter().map(|(_, r)| r.size).sum::<usize>());
        assert_eq!(s.used.len(), ready.len());
        assert!(ready.iter().all(|(k, r)| s.used.get(&r.turn) == Some(*k)));
        assert_eq!(s.names.values().map(HashSet::len).sum::<usize>(), s.slots.values().map(|s| s.names.iter().collect::<HashSet<_>>().len()).sum::<usize>());
    }

    #[test]
    fn names_expiry_and_the_memory_limit() {
        let cache = Arc::new(Cache::default());
        cache.reset(100_000);
        put(&cache, "a", &["x", "x 1"], "um", MINUTE);
        put(&cache, "b", &["x", "x 2"], "dois", MINUTE);
        put(&cache, "c", &[], "três", Duration::ZERO);
        assert_eq!((get(&cache, "a").as_deref(), get(&cache, "b").as_deref(), get(&cache, "c")), (Some("um"), Some("dois"), None));
        cache.clear("x 1");
        assert_eq!((get(&cache, "a"), get(&cache, "b").is_some()), (None, true));
        consistent(&cache);
        cache.clear("x");
        assert_eq!(get(&cache, "b"), None);
        consistent(&cache);
        cache.clear(ALL);
        assert!(cache.is_empty());

        // Sai o usado há mais tempo; o grande demais nem entra.
        let body = "x".repeat(15_000);
        for k in 0..6 {
            put(&cache, &k.to_string(), &["n"], &body, MINUTE);
        }
        assert!(get(&cache, "0").is_some());
        put(&cache, "6", &["n"], &body, MINUTE);
        assert_eq!((get(&cache, "0").is_some(), get(&cache, "1")), (true, None));
        put(&cache, "grande", &[], &"x".repeat(30_000), MINUTE);
        assert_eq!(get(&cache, "grande"), None);
        consistent(&cache);
    }

    #[test]
    fn who_runs_for_the_others() {
        let cache = Arc::new(Cache::default());
        cache.reset(100_000);
        let names = || vec!["x".to_string()];
        let Found::Lead(fill) = cache.find("a", true, names, MINUTE) else { panic!() };
        let Found::Wait(waiting) = cache.find("a", true, names, MINUTE) else { panic!() };
        // Limpo no meio: quem já esperava recebe, e quem chega depois roda de novo.
        cache.clear("x");
        let Found::Lead(second) = cache.find("a", true, names, MINUTE) else { panic!() };
        fill.finish(&rule(), None, Ok(ApiResponse::text("velho"))).unwrap();
        assert_eq!(&waiting.borrow().as_ref().unwrap().body[..], b"velho");
        assert!(matches!(cache.find("a", true, names, MINUTE), Found::Wait(_)), "o velho não entra no lugar do novo");
        second.finish(&rule(), None, Ok(ApiResponse::text("novo"))).unwrap();
        assert_eq!(get(&cache, "a").as_deref(), Some("novo"));

        // Uma falha ou uma resposta que não se guarda solta quem espera.
        for refused in [Err(ApiError::not_found("")), Ok(ApiResponse::created(&1)), Ok(ApiResponse::text("x").with_header("Set-Cookie", "a=1")), Ok(ApiResponse::text("x").with_header("Cache-Control", "no-store"))] {
            cache.clear(ALL);
            let Found::Lead(fill) = cache.find("a", true, names, MINUTE) else { panic!() };
            let Found::Wait(waiting) = cache.find("a", true, names, MINUTE) else { panic!() };
            let _ = fill.finish(&rule(), None, refused);
            assert!(waiting.has_changed().is_err() && waiting.borrow().is_none() && cache.is_empty());
        }
        consistent(&cache);
    }

    #[test]
    fn the_key_of_a_request() {
        let request = |id: i64| ApiRequest::from_values(serde_json::json!({ "id": id, "nada": null }).as_object().unwrap().clone());
        let ctx = |user: crate::ApiUser, query: &str| ApiContext { query: query.into(), ..ApiContext::for_test(Some(user)) };
        let user = |id: &str, permissions: &[&str]| crate::ApiUser::new(id, permissions);
        let mut rule = rule();
        let base = rule.key("r", &request(1), &ctx(user("ana", &["a", "b"]), "x=1&y=2"));
        assert_eq!(base, rule.key("r", &request(1), &ctx(user("ana", &["b", "a"]), "y=2&x=1")));
        for other in [
            rule.key("r", &request(2), &ctx(user("ana", &["a", "b"]), "x=1&y=2")),
            rule.key("q", &request(1), &ctx(user("ana", &["a", "b"]), "x=1&y=2")),
            rule.key("r", &request(1), &ctx(user("bia", &["a", "b"]), "x=1&y=2")),
            rule.key("r", &request(1), &ctx(user("ana", &["a"]), "x=1&y=2")),
            rule.key("r", &request(1), &ctx(user("ana", &["a", "b"]).with("empresa", 2), "x=1&y=2")),
            rule.key("r", &request(1), &ctx(user("ana", &["a", "b"]), "x=1&y=3")),
        ] {
            assert_ne!(base, other);
        }
        rule.by = ApiCacheBy::Everyone;
        assert_eq!(rule.key("r", &request(1), &ctx(user("ana", &[]), "")), rule.key("r", &request(1), &ctx(user("bia", &["a"]), "")));
        assert_eq!(names(&["pedidos".into(), "pedido {id}/{nada}!".into(), "{".into()], &request(7)), ["pedidos", "pedido 7/!", "{"]);
    }
}
