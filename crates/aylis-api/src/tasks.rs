//! As tarefas agendadas (o `ApiTask`): rodam numa thread do servidor enquanto ele está ligado e, com
//! o `multi_instance`, uma vez só entre as cópias do programa.

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tokio::sync::Semaphore;

use crate::components::TaskFn;
use crate::limits::{Want, busy_with_the_same, code};
use crate::model::{Schedule, Task};
use crate::{ApiContext, ApiError};

/// O relógio é relido pelo menos neste passo: a hora pode ser acertada, e a máquina, suspensa.
const STEP: Duration = Duration::from_secs(20);
/// Quantas tarefas rodam ao mesmo tempo; as outras esperam a vez.
pub(crate) const TOGETHER: usize = 16;

/// Uma tarefa pronta para rodar.
pub(crate) struct TaskRun {
    /// `dmRotinas.tskLimpar`.
    pub name: Arc<str>,
    pub schedule: Schedule,
    pub job: TaskFn,
}

impl TaskRun {
    pub fn new(task: &Task, job: TaskFn) -> Result<Self, String> {
        Ok(Self { name: format!("{}.{}", task.form, task.name).into(), schedule: task.schedule()?, job })
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Espera cada hora da tarefa e a roda. Parar é abortar: a que já começou termina.
pub(crate) async fn watch(task: TaskRun, app: String, places: Arc<Semaphore>, context: impl Fn() -> ApiContext + Send) {
    let task = Arc::new(task);
    let mut after = now_ms();
    while let Some(due) = task.schedule.next(after) {
        loop {
            let left = due - now_ms();
            if left <= 0 {
                break;
            }
            tokio::time::sleep(STEP.min(Duration::from_millis(left as u64))).await;
        }
        let Ok(place) = places.clone().acquire_owned().await else { return };
        let (run, mut ctx, app) = (task.clone(), context(), app.clone());
        ctx.route = format!("TASK {}", task.name).into();
        // Sem esperar o fim: a hora seguinte com esta ainda rodando é pulada lá dentro.
        tokio::task::spawn_blocking(move || {
            let _place = place;
            if let Err(e) = attempt(&run, &app, due, &ctx) {
                aylis_core::stderr_line!("API: a tarefa {}: {}", run.name, if e.detail.is_empty() { &e.message } else { &e.detail });
            }
        });
        // O que passou enquanto a máquina dormia vale uma vez só.
        after = due.max(now_ms());
    }
}

/// Roda a tarefa da hora `due`, se nenhuma outra cópia a rodou nem ela mesma ainda está rodando.
fn attempt(task: &TaskRun, app: &str, due: i64, ctx: &ApiContext) -> Result<(), ApiError> {
    let key = |what: &[u8]| code(&[b"task", app.as_bytes(), task.name.as_bytes(), what]);
    let Some(limits) = &ctx.limits else { return Ok(()) };
    let _hold = match limits.enter_now(&Want { key: key(b"running"), limit: 1, busy: busy_with_the_same }) {
        Ok(hold) => hold,
        Err(e) if e.status == 409 => return Ok(()),
        Err(e) => return Err(e),
    };
    if !limits.first(&key(due.to_string().as_bytes()), task.schedule.memory())? {
        return Ok(());
    }
    let counters = ctx.metrics.as_ref().map(|m| m.route(&ctx.route).start());
    let started = Instant::now();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (task.job)(ctx)))
        .unwrap_or_else(|panic| Err(ApiError::internal(format!("pânico: {}", crate::server::panic_text(&*panic)))));
    if let Some(c) = counters {
        c.done(if result.is_ok() { 200 } else { 500 }, started.elapsed().as_micros() as u64);
    }
    result
}
