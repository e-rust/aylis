//! O que a fachada acrescenta ao [`Ui`]: o trabalho em segundo plano com progresso
//! ([`UiExt::background_progress`]) ou que só entrega o último pedido
//! ([`UiExt::background_latest`]), e o acesso ao form de dentro de um `Frame`
//! ([`UiExt::with_form_in`]). O `aylis::prelude` traz o trait.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};

use aylis_core::exception::{Exception, panic_message};
use aylis_core::post::Poster;
use aylis_core::{ComponentId, Ui};

/// A trava mesmo depois de um pânico de quem a tinha: a fila continua valendo.
fn locked<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

type Handler<P> = Box<dyn FnMut(&mut Ui, P) + Send>;

struct Reports<P> {
    /// Os valores por entregar, e se cada um pode ser trocado pelo seguinte.
    queue: VecDeque<(P, bool)>,
    /// Uma entrega já está a caminho da tela.
    on_the_way: bool,
    /// O dono foi liberado.
    gone: bool,
    /// Fora daqui enquanto roda: um handler que abre um diálogo pode deixar outra entrega chegar.
    handler: Option<Handler<P>>,
}

/// O que o trabalho do [`UiExt::background_progress`] recebe para contar por onde anda. Pode ir
/// para outras threads (`clone`).
pub struct Progress<P> {
    owner: ComponentId,
    poster: Poster,
    shared: Arc<Mutex<Reports<P>>>,
}

impl<P> Clone for Progress<P> {
    fn clone(&self) -> Self {
        Self { owner: self.owner, poster: self.poster.clone(), shared: self.shared.clone() }
    }
}

impl<P: Send + 'static> Progress<P> {
    /// Entrega `value` na tela; todos chegam, na ordem. `false`: o dono foi liberado (o form
    /// fechou), e o trabalho já pode parar.
    pub fn report(&self, value: P) -> bool {
        self.send(value, false)
    }

    /// Como o [`report`](Self::report), mas só o mais novo importa (a porcentagem de uma barra): o
    /// valor que a tela ainda não recebeu é trocado por este, e um laço rápido não a enche.
    pub fn report_latest(&self, value: P) -> bool {
        self.send(value, true)
    }

    fn send(&self, value: P, replaceable: bool) -> bool {
        let mut s = locked(&self.shared);
        if s.gone {
            return false;
        }
        if replaceable && s.queue.back().is_some_and(|(_, r)| *r) {
            s.queue.pop_back();
        }
        s.queue.push_back((value, replaceable));
        if !std::mem::replace(&mut s.on_the_way, true) {
            drop(s);
            let (owner, shared) = (self.owner, self.shared.clone());
            self.poster.post(move |ui| deliver(ui, owner, &shared));
        }
        true
    }
}

/// Entrega na tela o que está na fila. Um pânico do handler vira o erro do app, como num evento,
/// e o valor seguinte chega do mesmo jeito.
fn deliver<P>(ui: &mut Ui, owner: ComponentId, shared: &Mutex<Reports<P>>) {
    let mut handler = {
        let mut s = locked(shared);
        s.on_the_way = false;
        // Já rodando (uma entrega dentro da outra): a de fora continua a fila.
        let Some(handler) = s.handler.take() else { return };
        handler
    };
    loop {
        let value = {
            let mut s = locked(shared);
            if !ui.contains(owner) {
                s.gone = true;
                s.queue.clear();
            }
            match s.queue.pop_front() {
                Some((value, _)) => value,
                None => {
                    s.handler = Some(handler);
                    return;
                }
            }
        };
        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| handler(ui, value))) {
            let (message, path) = (panic_message(payload.as_ref()), ui.path_of(owner));
            ui.raise_exception(Exception { message, path, event: "background_progress".into() });
        }
    }
}

type Done = Box<dyn FnOnce(&mut Ui) + Send>;
type Job = Box<dyn FnOnce() -> Done + Send>;

/// Os trabalhos do [`UiExt::background_latest`]: por dono e chave, o próximo a rodar. A chave
/// presente quer dizer que um está rodando.
#[derive(Default)]
struct Latest(HashMap<(ComponentId, String), Option<Job>>);

/// Roda o próximo trabalho da chave (com threads, em outra; no navegador, aqui mesmo).
fn run_next(ui: &mut Ui, key: (ComponentId, String), threads: bool) {
    let alive = ui.contains(key.0);
    let jobs = &mut ui.extension::<Latest>().0;
    let Some(job) = jobs.get_mut(&key).and_then(Option::take).filter(|_| alive) else {
        jobs.remove(&key);
        return;
    };
    let poster = ui.poster();
    let work = move || {
        let result = catch_unwind(AssertUnwindSafe(job));
        poster.post(move |ui| finished(ui, key, result.map_err(|p| panic_message(p.as_ref())), threads));
    };
    if threads {
        std::thread::spawn(work);
    } else {
        work();
    }
}

/// Um trabalho terminou: com outro pedido já esperando, este é velho e é descartado.
fn finished(ui: &mut Ui, key: (ComponentId, String), result: Result<Done, String>, threads: bool) {
    let owner = key.0;
    if ui.extension::<Latest>().0.get(&key).is_some_and(Option::is_some) {
        run_next(ui, key, threads);
        return;
    }
    ui.extension::<Latest>().0.remove(&key);
    if !ui.contains(owner) {
        return;
    }
    match result {
        Ok(done) => done(ui),
        Err(message) => {
            let path = ui.path_of(owner);
            ui.raise_exception(Exception { message, path, event: "background_latest".into() });
        }
    }
}

fn request(ui: &mut Ui, key: (ComponentId, String), job: Job, threads: bool) {
    let running = ui.extension::<Latest>().0.insert(key.clone(), Some(job)).is_some();
    if running {
        return; // o que está rodando chama este quando terminar
    }
    if threads {
        run_next(ui, key, threads);
    } else {
        // Depois dos eventos que já esperam: os pedidos seguidos viram um trabalho só.
        ui.poster().post(move |ui| run_next(ui, key, threads));
    }
}

/// O que a fachada acrescenta ao [`Ui`] (veja o módulo).
pub trait UiExt {
    /// Como o [`Ui::background`], com progresso: `work` roda em outra thread e conta por onde anda
    /// pelo [`Progress`] que recebe; cada valor chega ao `progress`, na tela; no fim, `done` recebe
    /// o resultado, depois de todos os valores. Liberado `owner` (o form fechou), nada mais chega.
    ///
    /// No navegador não há threads: `work` roda na da tela, que fica parada até ele terminar, e só
    /// então os valores chegam (do [`Progress::report_latest`], só o último).
    ///
    /// ```ignore
    /// ui.background_progress(
    ///     self.form,
    ///     move |p| arquivos.iter().enumerate().take_while(|(i, a)| { copiar(a); p.report_latest(*i) }).count(),
    ///     move |ui, i| pbCopia.set_value(ui, i as f64),
    ///     |ui, quantos| avisar(ui, quantos),
    /// );
    /// ```
    fn background_progress<P: Send + 'static, T: Send + 'static>(
        &mut self,
        owner: ComponentId,
        work: impl FnOnce(&Progress<P>) -> T + Send + 'static,
        progress: impl FnMut(&mut Ui, P) + Send + 'static,
        done: impl FnOnce(&mut Ui, T) + Send + 'static,
    );

    /// Um trabalho em outra thread do qual só o último pedido interessa: a prévia de um efeito caro
    /// enquanto o usuário arrasta um `TrackBar`, a busca a cada tecla. Por `owner` e `key`, um só
    /// roda de cada vez; os pedidos que chegam enquanto isso trocam uns aos outros, e o resultado
    /// de um que já tem sucessor é descartado. `done` só recebe o do último.
    ///
    /// No navegador, sem threads, os pedidos seguidos viram um só trabalho, que roda na thread da
    /// tela depois dos eventos que já esperavam.
    fn background_latest<T: Send + 'static>(
        &mut self,
        owner: ComponentId,
        key: impl Into<String>,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Ui, T) + Send + 'static,
    );

    /// O [`Ui::with_form`] a partir de quem mostra o form (um `Frame`, um painel onde ele foi
    /// criado): roda `f` com a instância do primeiro form do tipo `T` dentro de `container`, ou do
    /// que o contém, se não houver um dentro. Com um handler desse form rodando, `f` espera ele
    /// terminar. `false`: não achou.
    ///
    /// ```ignore
    /// ui.with_form_in(self.fraCliente.id, |form: &mut FraCliente, ui| form.carregar(ui, codigo));
    /// ```
    fn with_form_in<T: 'static>(&mut self, container: ComponentId, f: impl FnOnce(&mut T, &mut Ui) + 'static) -> bool;
}

impl UiExt for Ui {
    fn background_progress<P: Send + 'static, T: Send + 'static>(
        &mut self,
        owner: ComponentId,
        work: impl FnOnce(&Progress<P>) -> T + Send + 'static,
        progress: impl FnMut(&mut Ui, P) + Send + 'static,
        done: impl FnOnce(&mut Ui, T) + Send + 'static,
    ) {
        let reports = Reports { queue: VecDeque::new(), on_the_way: false, gone: false, handler: Some(Box::new(progress) as Handler<P>) };
        let progress = Progress { owner, poster: self.poster(), shared: Arc::new(Mutex::new(reports)) };
        self.background(owner, move || work(&progress), done);
    }

    fn background_latest<T: Send + 'static>(
        &mut self,
        owner: ComponentId,
        key: impl Into<String>,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Ui, T) + Send + 'static,
    ) {
        let job: Job = Box::new(move || {
            let value = work();
            Box::new(move |ui: &mut Ui| done(ui, value)) as Done
        });
        request(self, (owner, key.into()), job, !cfg!(target_arch = "wasm32"));
    }

    fn with_form_in<T: 'static>(&mut self, container: ComponentId, f: impl FnOnce(&mut T, &mut Ui) + 'static) -> bool {
        if !self.contains(container) {
            return false;
        }
        let mut forms = Vec::new();
        let mut level: VecDeque<ComponentId> = self.children(container).to_vec().into();
        while let Some(id) = level.pop_front() {
            if self.form_of(id) == id {
                if self.form_instance::<T>(id).is_some() {
                    return self.with_form::<T>(id, f);
                }
                forms.push(id);
            }
            level.extend(self.children(id).iter().copied());
        }
        // Nenhuma livre: a que está com um handler (o `with_form` a acha e espera) ou a de fora.
        // O `with_form` que não acha larga a função: ela fica guardada aqui para o próximo.
        let f = Rc::new(RefCell::new(Some(f)));
        forms.push(container);
        forms.into_iter().any(|id| {
            let f = f.clone();
            self.with_form::<T>(id, move |form, ui| {
                let f = f.borrow_mut().take();
                if let Some(f) = f {
                    f(form, ui);
                }
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O caminho do navegador (sem threads): os pedidos seguidos viram um trabalho só, o último.
    #[test]
    fn without_threads_the_requests_in_a_row_become_one() {
        let mut ui = Ui::new();
        let owner = ui.add_root(aylis_controls_system::DataModule::default());
        let (runs, seen) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
        let ask = |ui: &mut Ui, n: i32| {
            let (runs, seen) = (runs.clone(), seen.clone());
            let job: Job = Box::new(move || {
                locked(&runs).push(n);
                Box::new(move |_: &mut Ui| locked(&seen).push(n)) as Done
            });
            request(ui, (owner, "efeito".into()), job, false);
        };
        for n in 1..=5 {
            ask(&mut ui, n);
        }
        assert!(locked(&runs).is_empty(), "nada roda dentro do evento que pediu");
        for _ in 0..4 {
            ui.process_posted();
        }
        assert_eq!((locked(&runs).clone(), locked(&seen).clone()), (vec![5], vec![5]));
        ask(&mut ui, 6);
        for _ in 0..4 {
            ui.process_posted();
        }
        assert_eq!(*locked(&seen), [5, 6], "terminado, o próximo pedido roda de novo");
        assert!(ui.extension::<Latest>().0.is_empty());
    }
}
