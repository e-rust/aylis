//! O que o app mediu pelo canal de desenvolvimento (`profile_take`): os blocos, o resumo e o rastro em
//! arquivo. O Profiler da IDE desenha, e o `profile` do MCP resume.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use aylis_core::profile::Lane;
use serde_json::{Value, json};

/// Um bloco recebido do app.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub lane: Lane,
    pub name: String,
    pub start: f64,
    pub duration: f64,
    pub depth: u32,
    pub thread: u32,
}

/// O que foi gravado.
#[derive(Default)]
pub struct Recording {
    pub blocks: Vec<Block>,
    /// A memória do app (bytes) no tempo.
    pub memory: Vec<(f64, f64)>,
    /// As imagens guardadas pelos renderizadores na última amostra: quantas e os bytes.
    pub images: Option<(f64, f64)>,
    /// As amostras da pilha da thread da interface (de fora para dentro), para a árvore de
    /// chamadas e o flame graph.
    pub stacks: Vec<Vec<String>>,
    pub dropped: u64,
    /// O custo das camadas com mistura de cada pintura no Direct2D (uma amostra por pintura e
    /// por nome, de [`BLEND_SAMPLES`]): o nome, o tempo e o valor.
    pub blends: Vec<(String, f64, f64)>,
}

/// As amostras que o Direct2D grava por pintura (os `PROFILE_BLEND_*` do `aylis-d2d`): as
/// camadas com mistura, os `Flush` e as cópias do fundo, e a chave de cada uma no resumo.
pub const BLEND_SAMPLES: [(&str, &str); 3] = [("camadas de mistura", "layers"), ("flush da mistura", "flushes"), ("cópias do fundo", "backdrop_copies")];

impl Recording {
    /// Acrescenta uma resposta do `profile_take`.
    pub fn add(&mut self, answer: &Value) {
        for s in answer["spans"].as_array().into_iter().flatten() {
            let Some(lane) = s[0].as_str().and_then(Lane::parse) else { continue };
            self.blocks.push(Block {
                lane,
                name: s[1].as_str().unwrap_or_default().to_string(),
                start: s[2].as_f64().unwrap_or(0.0),
                duration: s[3].as_f64().unwrap_or(0.0),
                depth: s[4].as_u64().unwrap_or(0) as u32,
                thread: s[5].as_u64().unwrap_or(0) as u32,
            });
        }
        for s in answer["samples"].as_array().into_iter().flatten() {
            let value = s[2].as_f64().unwrap_or(0.0);
            match s[0].as_str() {
                Some("memória") => self.memory.push((s[1].as_f64().unwrap_or(0.0), value)),
                Some("imagens no cache") => self.images.get_or_insert((0.0, 0.0)).0 = value,
                Some("memória das imagens") => self.images.get_or_insert((0.0, 0.0)).1 = value,
                Some(name) if BLEND_SAMPLES.iter().any(|(n, _)| *n == name) => self.blends.push((name.to_string(), s[1].as_f64().unwrap_or(0.0), value)),
                _ => {}
            }
        }
        for s in answer["stacks"].as_array().into_iter().flatten() {
            let frames: Vec<String> = s[1].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(str::to_string)).collect();
            if !frames.is_empty() {
                self.stacks.push(frames);
            }
        }
        self.dropped += answer["dropped"].as_u64().unwrap_or(0);
    }

    /// O fim do último bloco (ou amostra).
    pub fn end(&self) -> f64 {
        let blocks = self.blocks.iter().map(|b| b.start + b.duration).fold(0.0, f64::max);
        self.memory.last().map_or(blocks, |m| blocks.max(m.0))
    }

    /// O formato próprio ("Salvar rastro…" em `.aylisprof`): o mesmo JSON do `profile_take`,
    /// com a marca do formato; [`Recording::parse`] reabre.
    pub fn to_json(&self) -> Value {
        let mut samples: Vec<Value> = self.memory.iter().map(|(t, v)| json!(["memória", t, v])).collect();
        if let Some((count, bytes)) = self.images {
            let t = self.end();
            samples.push(json!(["imagens no cache", t, count]));
            samples.push(json!(["memória das imagens", t, bytes]));
        }
        samples.extend(self.blends.iter().map(|(n, t, v)| json!([n, t, v])));
        json!({
            "aylis_profile": 1,
            "spans": self.blocks.iter().map(|b| json!([b.lane.name(), b.name, b.start, b.duration, b.depth, b.thread])).collect::<Vec<_>>(),
            "samples": samples,
            "stacks": self.stacks.iter().map(|s| json!([0.0, s])).collect::<Vec<_>>(),
            "dropped": self.dropped,
        })
    }

    /// Reabre um rastro salvo no formato próprio.
    pub fn parse(text: &str) -> Result<Recording, String> {
        let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("rastro inválido: {e}"))?;
        if value.get("aylis_profile").is_none() {
            return Err("não é um rastro do Profiler do Aylis (.aylisprof)".into());
        }
        let mut rec = Recording::default();
        rec.add(&value);
        Ok(rec)
    }

    /// O formato de eventos do Chrome (`traceEvents`), que o Perfetto (ui.perfetto.dev) e o
    /// `chrome://tracing` abrem: cada bloco é um evento completo (`X`) com o começo e a duração
    /// em microssegundos, a faixa como categoria e a thread do app; a memória, um contador (`C`).
    pub fn chrome_trace(&self) -> Value {
        let us = |s: f64| (s * 1_000_000.0 * 1000.0).round() / 1000.0;
        let mut events = vec![json!({ "name": "process_name", "ph": "M", "pid": 1, "tid": 0, "args": { "name": "app" } })];
        let mut threads: Vec<u32> = self.blocks.iter().map(|b| b.thread).collect();
        threads.sort_unstable();
        threads.dedup();
        for t in threads {
            let name = if t == 0 { "interface".to_string() } else { format!("thread {t}") };
            events.push(json!({ "name": "thread_name", "ph": "M", "pid": 1, "tid": t, "args": { "name": name } }));
        }
        for b in &self.blocks {
            events.push(json!({ "name": b.name, "cat": b.lane.name(), "ph": "X", "ts": us(b.start), "dur": us(b.duration), "pid": 1, "tid": b.thread }));
        }
        for (t, bytes) in &self.memory {
            events.push(json!({ "name": "memória", "ph": "C", "ts": us(*t), "pid": 1, "tid": 0, "args": { "MB": (bytes / 1_048_576.0 * 100.0).round() / 100.0 } }));
        }
        json!({ "traceEvents": events, "displayTimeUnit": "ms", "otherData": { "source": "Aylis Profiler", "dropped": self.dropped } })
    }

    /// O resumo para quem não vê a tela (o `profile` do MCP): os handlers e os quadros mais
    /// lentos, o que mais tomou tempo e a memória, sem o rastro inteiro.
    pub fn summary(&self, top: usize) -> Value {
        let rows = aggregate(&self.blocks);
        let row = |r: &Row| {
            json!({ "lane": r.lane.name(), "name": r.name, "calls": r.calls, "total_ms": round_ms(r.total), "own_ms": round_ms(r.own), "average_ms": round_ms(r.average()), "max_ms": round_ms(r.max) })
        };
        let mut handlers: Vec<&Row> = rows.iter().filter(|r| r.lane == Lane::Handler || r.lane == Lane::Event).collect();
        handlers.sort_by(|a, b| b.max.total_cmp(&a.max).then(b.total.total_cmp(&a.total)));
        // Um quadro: a pintura de cada vez (com o layout e a GPU em faixas à parte).
        let mut frames: Vec<&Block> = self.blocks.iter().filter(|b| b.lane == Lane::Paint && b.depth == 0).collect();
        let slow = frames.iter().filter(|b| b.duration > 1.0 / 60.0).count();
        frames.sort_by(|a, b| b.duration.total_cmp(&a.duration));
        let peak = self.memory.iter().map(|m| m.1).fold(0.0, f64::max);
        // As camadas com mistura no Direct2D: o total e a média por pintura (cada pintura
        // grava uma amostra de cada).
        let mut blends = serde_json::Map::new();
        for (name, key) in BLEND_SAMPLES {
            let values: Vec<f64> = self.blends.iter().filter(|(n, ..)| n == name).map(|(.., v)| *v).collect();
            if !values.is_empty() {
                let total: f64 = values.iter().sum();
                blends.insert(key.to_string(), json!({ "total": total, "per_paint": (total / values.len() as f64 * 100.0).round() / 100.0 }));
            }
        }
        json!({
            "seconds": (self.end() * 1000.0).round() / 1000.0,
            "blocks": self.blocks.len(),
            "dropped": self.dropped,
            "slowest_handlers": handlers.iter().take(top).map(|r| row(r)).collect::<Vec<_>>(),
            "frames": { "count": frames.len(), "over_16_7_ms": slow, "slowest": frames.iter().take(top).map(|b| json!({ "name": b.name, "at_s": (b.start * 1000.0).round() / 1000.0, "ms": round_ms(b.duration) })).collect::<Vec<_>>() },
            "most_time": rows.iter().take(top).map(row).collect::<Vec<_>>(),
            "memory_mb": { "last": self.memory.last().map(|m| (m.1 / 1_048_576.0 * 10.0).round() / 10.0), "peak": (peak > 0.0).then(|| (peak / 1_048_576.0 * 10.0).round() / 10.0) },
            "stack_samples": self.stacks.len(),
            "blend_layers": (!blends.is_empty()).then_some(Value::Object(blends)),
        })
    }
}

/// Segundos em milissegundos, com três casas.
fn round_ms(seconds: f64) -> f64 {
    (seconds * 1_000_000.0).round() / 1000.0
}

/// A extensão do rastro no formato próprio.
pub const TRACE_EXTENSION: &str = "aylisprof";

/// Grava o rastro: `.json` no formato de eventos do Chrome (Perfetto); outra extensão, no
/// formato próprio, que o "Abrir rastro…" reabre.
pub fn save_trace(rec: &Recording, path: &std::path::Path) -> Result<(), String> {
    let chrome = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"));
    let value = if chrome { rec.chrome_trace() } else { rec.to_json() };
    let text = serde_json::to_string(&value).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| format!("não consegui gravar {}: {e}", path.display()))
}

/// Uma linha da tabela de métodos.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub lane: Lane,
    pub name: String,
    pub calls: u64,
    pub total: f64,
    /// Sem o tempo dos blocos de dentro (um handler que dispara outro).
    pub own: f64,
    pub max: f64,
}

impl Row {
    pub fn average(&self) -> f64 {
        self.total / self.calls.max(1) as f64
    }
}

/// Soma os blocos por faixa e nome. O tempo próprio tira o dos blocos de dentro, na mesma
/// thread (um bloco começa dentro de outro e termina antes dele).
pub fn aggregate(blocks: &[Block]) -> Vec<Row> {
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by(|&a, &b| {
        let (x, y) = (&blocks[a], &blocks[b]);
        x.thread.cmp(&y.thread).then(x.start.total_cmp(&y.start)).then(y.duration.total_cmp(&x.duration))
    });
    let mut own: Vec<f64> = blocks.iter().map(|b| b.duration).collect();
    // A pilha dos blocos abertos (índice e fim).
    let mut open: Vec<(usize, f64)> = Vec::new();
    let mut thread = None;
    for &i in &order {
        let b = &blocks[i];
        if thread != Some(b.thread) {
            open.clear();
            thread = Some(b.thread);
        }
        while open.last().is_some_and(|&(_, end)| end <= b.start + 1e-9) {
            open.pop();
        }
        if let Some(&(parent, _)) = open.last() {
            own[parent] -= b.duration;
        }
        open.push((i, b.start + b.duration));
    }
    let mut rows: HashMap<(Lane, &str), Row> = HashMap::new();
    for (b, own) in blocks.iter().zip(own) {
        // O detalhe depois de " · " (a área de cada quadro) não separa linhas na tabela.
        let name = b.name.split(" · ").next().unwrap_or(&b.name);
        let row = rows.entry((b.lane, name)).or_insert_with(|| Row { lane: b.lane, name: name.to_string(), calls: 0, total: 0.0, own: 0.0, max: 0.0 });
        row.calls += 1;
        row.total += b.duration;
        row.own += own.max(0.0);
        row.max = row.max.max(b.duration);
    }
    let mut out: Vec<Row> = rows.into_values().collect();
    out.sort_by(|a, b| b.total.total_cmp(&a.total).then(a.name.cmp(&b.name)));
    out
}

/// O que o `profile` mediu desde o `start` (somado a cada `take`).
static MEASURED: Mutex<Option<Recording>> = Mutex::new(None);

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// `profile`: `start` liga a medição no app (do zero), `take` soma o que o app mediu e devolve
/// o resumo, `stop` pega o resto, desliga e resume.
/// `call` manda um comando ao app escolhido e espera a resposta.
pub fn tool(args: &Value, call: impl Fn(Option<&Value>, Value) -> Result<Value, String>) -> Result<Value, String> {
    let app = args.get("app");
    let top = args.get("top").and_then(Value::as_u64).unwrap_or(10).clamp(1, 100) as usize;
    match arg(args, "action") {
        "start" => {
            call(app, json!({ "cmd": "profile", "on": true }))?;
            *MEASURED.lock().map_err(|_| "profile ocupado")? = Some(Recording::default());
            Ok(json!({ "measuring": true, "note": "medindo: use o app (ou app_command) e chame profile com action take (o resumo até agora) ou stop (para e resume)" }))
        }
        "" | "take" | "stop" => {
            let stop = arg(args, "action") == "stop";
            let answer = call(app, json!({ "cmd": "profile_take" }))?;
            if stop {
                call(app, json!({ "cmd": "profile", "on": false }))?;
            }
            let mut measured = MEASURED.lock().map_err(|_| "profile ocupado")?;
            let rec = measured.get_or_insert_with(Recording::default);
            rec.add(&answer);
            let mut summary = rec.summary(top);
            summary["measuring"] = json!(!stop);
            if rec.blocks.is_empty() {
                summary["note"] = json!("nada medido: chame profile com action start antes e use o app");
            }
            let file = arg(args, "trace_file");
            if !file.is_empty() {
                save_trace(rec, &PathBuf::from(file))?;
                summary["trace_file"] = json!(file);
            }
            Ok(summary)
        }
        other => Err(format!("action desconhecida: {other} (start, take ou stop)")),
    }
}
