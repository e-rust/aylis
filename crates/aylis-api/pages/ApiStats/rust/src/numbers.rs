//! As contas da página: o que a API manda (`data.json` e `history.json`) nas linhas das grades, nos
//! totais e nos pontos dos gráficos. Sem tela: dá para testar sozinho.

use aylis::json::serde_json::{Value, json};

/// Os pontos guardados do gráfico ao vivo (5 s cada: 10 minutos).
const SAMPLES: usize = 120;

fn number(value: &Value, name: &str) -> f64 {
    value[name].as_f64().unwrap_or_default()
}

fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value[name].as_array().map_or(&[], Vec::as_slice)
}

fn per(total: f64, count: f64) -> f64 {
    if count == 0.0 { 0.0 } else { total / count }
}

/// A soma de todas as rotas.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Totals {
    pub requests: f64,
    pub refused: f64,
    pub failed: f64,
    pub total_ms: f64,
    pub bytes_in: f64,
    pub bytes_out: f64,
}

impl Totals {
    /// O que mudou desde `before`.
    fn less(&self, before: &Totals) -> Totals {
        Totals {
            requests: self.requests - before.requests,
            refused: self.refused - before.refused,
            failed: self.failed - before.failed,
            total_ms: self.total_ms - before.total_ms,
            bytes_in: self.bytes_in - before.bytes_in,
            bytes_out: self.bytes_out - before.bytes_out,
        }
    }

    pub fn of(rows: &[Value]) -> Totals {
        let sum = |name: &str| rows.iter().map(|r| number(r, name)).sum();
        Totals { requests: sum("requests"), refused: sum("refused"), failed: sum("failed"), total_ms: sum("total_ms"), bytes_in: sum("bytes_in"), bytes_out: sum("bytes_out") }
    }

    /// As falhas em cada 100 pedidos.
    pub fn failed_percent(&self) -> f64 {
        per(self.failed * 100.0, self.requests)
    }

    pub fn average_ms(&self) -> f64 {
        per(self.total_ms, self.requests)
    }
}

/// Em até quanto tempo 95% dos pedidos foram atendidos, pelo limite da faixa.
pub fn slowest(times: &[f64], buckets: &[f64], max: f64) -> f64 {
    let wanted = (times.iter().sum::<f64>() * 0.95).ceil();
    let mut sum = 0.0;
    for (i, n) in times.iter().enumerate() {
        sum += n;
        if wanted > 0.0 && sum >= wanted {
            return buckets.get(i).map_or(max, |b| b.min(max));
        }
    }
    0.0
}

fn floats(value: &Value) -> Vec<f64> {
    value.as_array().into_iter().flatten().filter_map(Value::as_f64).collect()
}

/// O tempo em que 95% dos pedidos de todas as rotas foram atendidos.
pub fn slowest_of_all(data: &Value) -> f64 {
    let buckets = floats(&data["time_buckets"]);
    let mut times = vec![0.0; buckets.len() + 1];
    for route in list(data, "routes") {
        for (sum, n) in times.iter_mut().zip(floats(&route["times"])) {
            *sum += n;
        }
    }
    slowest(&times, &buckets, list(data, "routes").iter().map(|r| number(r, "max_ms")).fold(0.0, f64::max))
}

/// As linhas da grade de rotas, da mais pedida à menos. `other`: o nome do que não era de rota nenhuma.
pub fn routes(data: &Value, other: &str) -> Value {
    let buckets = floats(&data["time_buckets"]);
    let mut rows: Vec<&Value> = list(data, "routes").iter().collect();
    rows.sort_by(|a, b| number(b, "requests").total_cmp(&number(a, "requests")));
    let row = |r: &&Value| {
        let n = |name: &str| number(r, name);
        let times = floats(&r["times"]);
        json!({
            "code": r["route"],
            "route": r["route"].as_str().filter(|r| *r != "-").unwrap_or(other),
            "requests": n("requests") as i64,
            "refused": n("refused") as i64,
            "failed": n("failed") as i64,
            "cached": n("cached") as i64,
            "average": per(n("total_ms"), n("requests")),
            "p95": slowest(&times, &buckets, n("max_ms")),
            "max": n("max_ms"),
            "received": n("bytes_in") / 1024.0,
            "sent": n("bytes_out") / 1024.0,
            "connections": r["connections"].as_f64().map(|c| c as i64),
            "messages": (n("messages_in") + n("messages_out")) as i64,
        })
    };
    rows.iter().map(row).collect()
}

/// As linhas da grade dos bancos.
pub fn pools(data: &Value) -> Value {
    let row = |p: &Value| {
        let mut row = p.clone();
        row["wait_ms"] = per(number(p, "wait_ms"), number(p, "waited")).into();
        row
    };
    list(data, "pools").iter().map(row).collect()
}

/// As linhas da grade dos comandos, do que mais tomou tempo ao que menos.
pub fn statements(data: &Value) -> Value {
    let mut rows: Vec<&Value> = list(data, "statements").iter().collect();
    rows.sort_by(|a, b| number(b, "total_ms").total_cmp(&number(a, "total_ms")));
    let row = |s: &&Value| {
        let n = |name: &str| number(s, name);
        let text = |name: &str| s[name].as_str().unwrap_or_default();
        json!({
            "key": format!("{}\n{}\n{}", text("database"), text("source"), text("sql")),
            "sql": text("sql").split_whitespace().collect::<Vec<_>>().join(" "),
            "source": text("source"),
            "database": text("database"),
            "count": n("count") as i64,
            "errors": n("errors") as i64,
            "rows": n("rows") as i64,
            "total": n("total_ms"),
            "average": per(n("total_ms"), n("count")),
            "max": n("max_ms"),
        })
    };
    rows.iter().map(row).collect()
}

/// Um ponto dos gráficos.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Segundos desde 1970.
    pub moment: f64,
    /// Os pedidos do grupo.
    pub requests: f64,
    pub refused: f64,
    pub failed: f64,
    pub average_ms: f64,
    /// Os bytes por segundo, recebidos e enviados.
    pub received: f64,
    pub sent: f64,
}

impl Point {
    /// `seconds`: o tempo em que a soma aconteceu; `group`: o do grupo do gráfico.
    fn new(moment: f64, t: Totals, seconds: f64, group: f64) -> Point {
        let grouped = |n: f64| per(n * group, seconds);
        Point {
            moment,
            requests: grouped(t.requests),
            refused: grouped(t.refused),
            failed: grouped(t.failed),
            average_ms: t.average_ms(),
            received: per(t.bytes_in, seconds),
            sent: per(t.bytes_out, seconds),
        }
    }
}

/// O grupo do gráfico ao vivo, em segundos.
pub const LIVE_GROUP: f64 = 10.0;

/// O gráfico ao vivo: o que mudou entre uma leitura e a seguinte.
#[derive(Default)]
pub struct Live {
    last: Option<(f64, Value, Totals)>,
    pub points: Vec<Point>,
}

impl Live {
    pub fn add(&mut self, data: &Value) {
        let (now, total) = (number(data, "now") / 1000.0, Totals::of(list(data, "routes")));
        if let Some((before, since, last)) = &self.last {
            // Outro `since`: a API religou, e a conta recomeçou.
            if *since == data["since"] && now > *before {
                self.points.push(Point::new(now, total.less(last), now - before, LIVE_GROUP));
            }
        }
        self.last = Some((now, data["since"].clone(), total));
        let extra = self.points.len().saturating_sub(SAMPLES);
        self.points.drain(..extra);
    }
}

/// Os pontos do histórico: as listas do `history.json`, uma por número.
pub fn history(data: &Value) -> Vec<Point> {
    let (from, step) = (number(data, "from"), number(data, "step").max(1.0));
    let of = |name: &str| floats(&data["points"][name]);
    let all = ["requests", "refused", "failed", "total_us", "bytes_in", "bytes_out"].map(of);
    // O grupo de 10 segundos de agora só é gravado quando termina: viria sempre vazio.
    let count = if step < 60.0 { all[0].len().saturating_sub(1) } else { all[0].len() };
    (0..count)
        .map(|i| {
            let [requests, refused, failed, total_us, bytes_in, bytes_out] = [0, 1, 2, 3, 4, 5].map(|n| all[n].get(i).copied().unwrap_or_default());
            Point::new(from + i as f64 * step, Totals { requests, refused, failed, total_ms: total_us / 1000.0, bytes_in, bytes_out }, step, step)
        })
        .collect()
}

/// A unidade em que a rede se lê melhor: o nome e quantos bytes ela tem.
pub fn network_unit(points: &[Point]) -> (&'static str, f64) {
    let most = points.iter().map(|p| p.received.max(p.sent)).fold(0.0, f64::max);
    if most >= 1024.0 * 1024.0 { ("MB/s", 1024.0 * 1024.0) } else { ("KB/s", 1024.0) }
}

/// A unidade em que um total se lê melhor.
pub fn size_unit(bytes: f64) -> (&'static str, f64) {
    const KB: f64 = 1024.0;
    if bytes >= KB * KB * KB { (" GB", KB * KB * KB) } else if bytes >= KB * KB { (" MB", KB * KB) } else { (" KB", KB) }
}

/// Um período que a página oferece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Period {
    Hour,
    Days(u32),
}

impl Period {
    /// Os períodos que cabem nos dias guardados.
    pub fn all(days: u32) -> Vec<Period> {
        let mut all = vec![Period::Hour];
        all.extend([1, 7, 30].into_iter().filter(|d| *d < days).map(Period::Days));
        all.push(Period::Days(days));
        all
    }

    pub fn minutes(self) -> u32 {
        match self {
            Period::Hour => 60,
            Period::Days(days) => days * 24 * 60,
        }
    }

    /// O agrupamento de quem acabou de escolher o período, em segundos.
    pub fn group(self) -> u32 {
        match self {
            Period::Hour | Period::Days(1) => 10,
            Period::Days(2..=7) => 300,
            Period::Days(_) => 3600,
        }
    }
}

/// Os agrupamentos e os nomes deles.
pub const GROUPS: [(u32, &str); 6] = [(10, "10 s"), (60, "1 min"), (300, "5 min"), (900, "15 min"), (1800, "30 min"), (3600, "1 h")];

/// Os que um período aceita: de 10 em 10 segundos, só até um dia.
pub fn groups(period: Period) -> &'static [(u32, &'static str)] {
    if period.minutes() <= 24 * 60 { &GROUPS } else { &GROUPS[1..] }
}

/// As linhas da grade das chamadas. `local`: a hora de quem vê, de milissegundos desde 1970.
pub fn calls(data: &Value, local: impl Fn(i64) -> String) -> Vec<Value> {
    let row = |c: &Value| {
        json!({
            "id": c["id"],
            "moment": local(c["moment"].as_i64().unwrap_or_default()),
            "ip": c["ip"],
            "user": c["user"],
            "status": c["status"],
            "ms": c["ms"],
            "received": number(c, "bytes_in") / 1024.0,
            "sent": number(c, "bytes_out") / 1024.0,
            "path": format!("{} {}", c["method"].as_str().unwrap_or_default(), c["path"].as_str().unwrap_or_default()),
        })
    };
    list(data, "calls").iter().map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(now: u64, since: u64, requests: u64) -> Value {
        json!({ "now": now, "since": since, "time_buckets": [5, 10, 25], "routes": [
            { "route": "GET /a", "requests": requests, "refused": 2, "failed": 1, "total_ms": 100.0, "max_ms": 40.0, "bytes_out": 2048, "times": [90, 5, 4, 1] },
            { "route": "-", "requests": 3, "max_ms": 1.0, "times": [3, 0, 0, 0] }
        ] })
    }

    #[test]
    fn the_rows_and_the_totals() {
        let d = data(0, 0, 100);
        let rows = routes(&d, "(outros)");
        assert_eq!((rows[0]["route"].as_str(), rows[1]["route"].as_str()), (Some("GET /a"), Some("(outros)")));
        assert_eq!((rows[0]["average"].as_f64(), rows[0]["p95"].as_f64(), rows[0]["sent"].as_f64()), (Some(1.0), Some(10.0), Some(2.0)));
        let total = Totals::of(list(&d, "routes"));
        assert_eq!((total.requests, total.failed_percent()), (103.0, 100.0 / 103.0));
        assert_eq!((slowest_of_all(&d), slowest(&[0.0, 0.0, 0.0, 1.0], &[5.0, 10.0, 25.0], 40.0), slowest(&[], &[], 9.0)), (10.0, 40.0, 0.0));
        assert_eq!(Totals::default().average_ms(), 0.0);
    }

    #[test]
    fn the_live_chart_counts_only_what_changed() {
        let mut live = Live::default();
        live.add(&data(10_000, 1, 100));
        assert!(live.points.is_empty());
        live.add(&data(15_000, 1, 110));
        assert_eq!((live.points[0].requests, live.points[0].failed), (20.0, 0.0));
        // A API religou: a contagem voltou, e nada fica negativo.
        live.add(&data(20_000, 2, 1));
        assert_eq!(live.points.len(), 1);
        (0..300).for_each(|i| live.add(&data(30_000 + i * 5000, 2, 1)));
        assert_eq!(live.points.len(), SAMPLES);
    }

    #[test]
    fn the_history_in_points() {
        let d = json!({ "from": 3600, "step": 10, "points": { "requests": [0, 12, 0], "refused": [0, 1], "failed": [0, 2], "total_us": [0, 60000], "bytes_in": [0, 100], "bytes_out": [0, 20480] } });
        let points = history(&d);
        assert_eq!((points.len(), points[0]), (2, Point { moment: 3600.0, ..Default::default() }));
        assert_eq!(points[1], Point { moment: 3610.0, requests: 12.0, refused: 1.0, failed: 2.0, average_ms: 5.0, received: 10.0, sent: 2048.0 });
        assert_eq!((network_unit(&points).0, network_unit(&[Point { sent: 2e6, ..Default::default() }]).0), ("KB/s", "MB/s"));
        assert_eq!((size_unit(10.0).0, size_unit(5e6).0, size_unit(5e9).0), (" KB", " MB", " GB"));
        assert!(history(&Value::Null).is_empty());
    }

    #[test]
    fn the_periods_and_the_groups() {
        assert_eq!(Period::all(30), [Period::Hour, Period::Days(1), Period::Days(7), Period::Days(30)]);
        assert_eq!((Period::all(1), Period::all(10)), (vec![Period::Hour, Period::Days(1)], vec![Period::Hour, Period::Days(1), Period::Days(7), Period::Days(10)]));
        assert_eq!((groups(Period::Days(1))[0].0, groups(Period::Days(7))[0].0), (10, 60));
        for period in Period::all(30) {
            assert!(groups(period).iter().any(|g| g.0 == period.group()));
        }
    }

    #[test]
    fn the_calls_of_a_route() {
        let d = json!({ "calls": [{ "id": 7, "moment": 5000, "method": "GET", "path": "/a", "ip": "10.0.0.1", "user": "ana", "status": 200, "ms": 1.5, "bytes_in": 0, "bytes_out": 512 }] });
        let rows = calls(&d, |ms| format!("{ms}"));
        assert_eq!((rows[0]["moment"].as_str(), rows[0]["sent"].as_f64(), rows[0]["path"].as_str()), (Some("5000"), Some(0.5), Some("GET /a")));
    }
}
