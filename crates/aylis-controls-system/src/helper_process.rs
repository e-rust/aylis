//! Um programa auxiliar do app (um conversor, um servidor local, um script): [`spawn_helper`] e o
//! componente [`HelperProcess`]. O programa abre sem janela, com cada argumento inteiro (sem
//! shell), e acaba junto com o app e com tudo o que ele mesmo abriu:
//!
//! - **Windows:** um Job Object com `KILL_ON_JOB_CLOSE`. O programa nasce parado, entra no job e só
//!   então roda, para nenhum filho escapar. O identificador do job morre com o app, também quando
//!   ele trava ou é encerrado pelo Gerenciador de Tarefas.
//! - **Linux:** um grupo de processos próprio (parar encerra o grupo) e o `PR_SET_PDEATHSIG`, que
//!   encerra o programa quando o app morre de qualquer jeito. Os filhos dele, nesse caso, dependem
//!   do próprio programa.
//! - **macOS:** o grupo de processos. O sistema não avisa a morte do pai: com o app derrubado à
//!   força, o programa continua.

use std::process::{Child, Command, ExitStatus, Stdio};

use aylis_core::{Component, EventArgs, EventCtx, MethodInfo, PropValue, properties};

/// Um programa auxiliar rodando. Ao cair, encerra o programa e os filhos dele.
#[derive(Debug)]
pub struct HelperChild {
    child: Child,
    /// Já acabou: o grupo dele já foi encerrado, e o número pode ser de outro.
    done: bool,
    #[cfg(windows)]
    job: imp::Job,
}

impl HelperChild {
    /// O número do processo.
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// O processo (a entrada e as saídas ligadas no `Command`).
    pub fn child(&mut self) -> &mut Child {
        &mut self.child
    }

    /// Acabou? O resultado, sem esperar. Quando acabou, os filhos que ele deixou são encerrados.
    pub fn try_wait(&mut self) -> std::io::Result<Option<ExitStatus>> {
        let status = self.child.try_wait()?;
        if status.is_some() {
            self.end_children();
        }
        Ok(status)
    }

    /// Espera o programa acabar sozinho e encerra os filhos que ele deixou.
    pub fn wait(&mut self) -> std::io::Result<ExitStatus> {
        let status = self.child.wait()?;
        self.end_children();
        Ok(status)
    }

    /// Encerra o programa e tudo o que ele abriu.
    pub fn kill(&mut self) {
        self.end_children();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    fn end_children(&mut self) {
        if std::mem::replace(&mut self.done, true) {
            return;
        }
        #[cfg(windows)]
        self.job.terminate();
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        imp::kill_group(self.child.id());
    }
}

impl Drop for HelperChild {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Abre `command` como programa auxiliar do app: sem janela, e encerrado com os filhos dele quando
/// o [`HelperChild`] cai ou o app acaba. A entrada e as saídas são as que o `command` pedir.
pub fn spawn_helper(command: Command) -> std::io::Result<HelperChild> {
    imp::spawn(command)
}

#[cfg(windows)]
mod imp {
    use super::HelperChild;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next};
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
    };
    use windows::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME};

    /// O Job Object do programa.
    #[derive(Debug)]
    pub struct Job(HANDLE);

    // SAFETY: o identificador de um job vale em qualquer thread do processo.
    unsafe impl Send for Job {}
    // SAFETY: as chamadas com o identificador são seguras em paralelo (o sistema sincroniza).
    unsafe impl Sync for Job {}

    impl Job {
        fn new() -> std::io::Result<Job> {
            // SAFETY: um job sem nome e sem segurança especial; o limite é uma estrutura local do
            // tamanho dito.
            unsafe {
                let job = Job(CreateJobObjectW(None, None)?);
                let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )?;
                Ok(job)
            }
        }

        pub fn terminate(&self) {
            // SAFETY: o job é deste objeto e continua aberto.
            let _ = unsafe { TerminateJobObject(self.0, 1) };
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: o identificador é só deste objeto; fechar encerra o que sobrou no job.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    pub fn spawn(mut command: std::process::Command) -> std::io::Result<HelperChild> {
        let job = Job::new()?;
        let mut child = command.creation_flags(CREATE_NO_WINDOW.0 | CREATE_SUSPENDED.0).spawn()?;
        // SAFETY: o identificador é do processo que acabou de abrir, e o `child` o mantém aberto.
        let joined = unsafe { AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())) }.map_err(std::io::Error::from);
        if let Err(e) = joined.and_then(|()| resume(child.id())) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        Ok(HelperChild { child, done: false, job })
    }

    /// Solta as threads do processo que nasceu parado (só há a principal).
    fn resume(pid: u32) -> std::io::Result<()> {
        // SAFETY: a foto das threads é do sistema e fechada no fim; cada thread é aberta só para
        // retomar e fechada logo.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)?;
            let mut entry = THREADENTRY32 { dwSize: std::mem::size_of::<THREADENTRY32>() as u32, ..Default::default() };
            let mut resumed = false;
            let mut more = Thread32First(snapshot, &mut entry).is_ok();
            while more {
                if entry.th32OwnerProcessID == pid {
                    if let Ok(thread) = OpenThread(THREAD_SUSPEND_RESUME, false, entry.th32ThreadID) {
                        resumed |= ResumeThread(thread) != u32::MAX;
                        let _ = CloseHandle(thread);
                    }
                }
                more = Thread32Next(snapshot, &mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
            if resumed { Ok(()) } else { Err(std::io::Error::other("a thread do programa não foi retomada")) }
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod imp {
    use super::HelperChild;
    use std::os::unix::process::CommandExt;

    pub fn kill_group(pid: u32) {
        // SAFETY: só manda o sinal ao grupo que nasceu com este programa (o número dele).
        unsafe { libc::killpg(pid as libc::pid_t, libc::SIGKILL) };
    }

    #[cfg(not(target_os = "linux"))]
    pub fn spawn(mut command: std::process::Command) -> std::io::Result<HelperChild> {
        Ok(HelperChild { child: command.process_group(0).spawn()?, done: false })
    }

    /// O `PR_SET_PDEATHSIG` vale para a thread que criou o processo, e não para o app: quem abre é
    /// uma thread que dura até o fim dele, senão o programa morreria com a thread de quem pediu.
    #[cfg(target_os = "linux")]
    pub fn spawn(mut command: std::process::Command) -> std::io::Result<HelperChild> {
        use std::sync::mpsc::{Sender, channel};
        type Request = (std::process::Command, Sender<std::io::Result<std::process::Child>>);
        static SPAWNER: std::sync::OnceLock<Option<Sender<Request>>> = std::sync::OnceLock::new();
        command.process_group(0);
        // SAFETY: entre o fork e o exec, só chamadas seguras ali (prctl e getppid), sem alocar.
        unsafe {
            let parent = libc::getpid();
            command.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL as libc::c_ulong) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                // O app morreu antes do prctl: o sinal não viria mais.
                if libc::getppid() != parent {
                    return Err(std::io::Error::from_raw_os_error(libc::ESRCH));
                }
                Ok(())
            });
        }
        let gone = || std::io::Error::other("a thread que abre os programas auxiliares não está rodando");
        let spawner = SPAWNER.get_or_init(|| {
            let (tx, rx) = channel::<Request>();
            std::thread::Builder::new()
                .name("aylis-helper-spawner".into())
                .spawn(move || {
                    for (mut command, reply) in rx {
                        let _ = reply.send(command.spawn());
                    }
                })
                .ok()
                .map(|_| tx)
        });
        let (reply, answer) = channel();
        spawner.as_ref().ok_or_else(gone)?.send((command, reply)).map_err(|_| gone())?;
        Ok(HelperChild { child: answer.recv().map_err(|_| gone())??, done: false })
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod imp {
    pub fn spawn(_command: std::process::Command) -> std::io::Result<super::HelperChild> {
        Err(std::io::Error::other(aylis_core::messages::t("Abrir outro programa não existe nesta plataforma.")))
    }
}

/// Um programa auxiliar do app, que acaba junto com ele: `start()` abre o `program` com os
/// `arguments` (sem janela e sem shell), `stop()` encerra o programa e tudo o que ele abriu, e
/// soltar o componente ou fechar o app faz o mesmo. Cada linha escrita pelo programa chega no
/// `on_output` (a saída) ou no `on_error_output` (a saída de erros), e o fim, no `on_exit`, com o
/// código de saída (-1 quando foi encerrado à força).
///
/// `running` e `pid` dizem o estado. No celular e no navegador o componente existe e o `start`
/// devolve o erro.
#[derive(Default)]
pub struct HelperProcess {
    /// O executável: o caminho ou um nome do PATH.
    pub program: String,
    /// Os argumentos, um por item (cada um chega inteiro ao programa, com espaços e aspas).
    pub arguments: Vec<String>,
    /// A pasta em que ele roda; vazia, a do app.
    pub directory: String,
    current: Option<Running>,
    /// Quantas vezes abriu: o aviso de uma execução anterior não vale para a de agora.
    generation: u64,
}

/// O que a tela guarda do programa aberto (quem espera o fim é uma thread).
struct Running {
    pid: u32,
    child: std::sync::Arc<std::sync::Mutex<HelperChild>>,
}

impl HelperProcess {
    /// O programa está rodando.
    pub fn running(&self) -> bool {
        self.current.is_some()
    }

    /// O número do processo (0: parado).
    pub fn pid(&self) -> i64 {
        self.current.as_ref().map_or(0, |r| r.pid.into())
    }

    fn set_running(&mut self, _: bool) {}
    fn set_pid(&mut self, _: i64) {}

    fn start(&mut self, ctx: &mut EventCtx<'_>) -> Result<(), String> {
        if ctx.ui.design_mode() {
            return Ok(());
        }
        if self.running() {
            return Err(aylis_core::messages::t("O programa já está rodando."));
        }
        let program = self.program.trim();
        if program.is_empty() {
            return Err(aylis_core::messages::t("Falta o programa (program)."));
        }
        let mut command = Command::new(program);
        command.args(&self.arguments).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let directory = self.directory.trim();
        if !directory.is_empty() {
            command.current_dir(directory);
        }
        let mut helper = spawn_helper(command).map_err(|e| format!("{program}: {e}"))?;
        self.generation += 1;
        let (id, generation) = (ctx.id, self.generation);
        let mut readers = Vec::new();
        let streams: [(&'static str, Option<Box<dyn std::io::Read + Send>>); 2] = [
            ("on_output", helper.child().stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)),
            ("on_error_output", helper.child().stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)),
        ];
        for (event, stream) in streams {
            let Some(stream) = stream else { continue };
            let poster = ctx.ui.poster();
            readers.push(std::thread::spawn(move || read_lines(stream, |line| {
                poster.post_to(id, move |ui| {
                    if ui.get::<HelperProcess>(id).is_some_and(|h| h.generation == generation) {
                        ui.fire(id, event, &EventArgs::Text(line));
                    }
                });
            })));
        }
        let pid = helper.pid();
        let child = std::sync::Arc::new(std::sync::Mutex::new(helper));
        let (waiting, poster) = (std::sync::Arc::downgrade(&child), ctx.ui.poster());
        std::thread::spawn(move || {
            // Pergunta em vez de travar no `wait`: o `stop` precisa do mesmo processo.
            let code = loop {
                std::thread::sleep(std::time::Duration::from_millis(50));
                let Some(child) = waiting.upgrade() else { return };
                let status = child.lock().unwrap_or_else(|e| e.into_inner()).try_wait();
                match status {
                    Ok(None) => {}
                    Ok(Some(status)) => break status.code().unwrap_or(-1),
                    Err(_) => break -1,
                }
            };
            // As últimas linhas antes do fim; um filho que ficou com a saída aberta não segura.
            let limit = std::time::Instant::now() + std::time::Duration::from_secs(1);
            while readers.iter().any(|r| !r.is_finished()) && std::time::Instant::now() < limit {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            poster.post_to(id, move |ui| {
                let Some(helper) = ui.get_mut::<HelperProcess>(id) else { return };
                if helper.generation != generation || helper.current.take().is_none() {
                    return;
                }
                ui.fire(id, "on_exit", &EventArgs::Value(PropValue::Int(code.into())));
            });
        });
        self.current = Some(Running { pid, child });
        Ok(())
    }

    /// Encerra o programa e os filhos dele; o `on_exit` não dispara (foi o app que pediu).
    pub fn stop(&mut self) {
        self.generation += 1;
        if let Some(running) = self.current.take() {
            running.child.lock().unwrap_or_else(|e| e.into_inner()).kill();
        }
    }
}

/// Entrega cada linha de `stream`, sem a quebra; o que não for UTF-8 sai com o sinal de troca.
fn read_lines(stream: impl std::io::Read, mut each: impl FnMut(String)) {
    use std::io::BufRead;
    let mut reader = std::io::BufReader::new(stream);
    let mut line = Vec::new();
    while matches!(reader.read_until(b'\n', &mut line), Ok(n) if n > 0) {
        while line.last().is_some_and(|b| matches!(b, b'\n' | b'\r')) {
            line.pop();
        }
        each(String::from_utf8_lossy(&line).into_owned());
        line.clear();
    }
}

impl Component for HelperProcess {
    fn class_name(&self) -> &'static str {
        "HelperProcess"
    }

    properties! {
        program: String => "Behavior",
        arguments: Vec<String> => "Behavior",
        directory: String => "Behavior";
        events: on_output: String, on_error_output: String, on_exit: i64;
        computed: running: bool => running / set_running,
        pid: i64 => pid / set_pid
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("start", &[], None), MethodInfo::new("stop", &[], None)];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, _args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "start" => self.start(ctx)?,
            "stop" => self.stop(),
            _ => return Err(format!("HelperProcess não tem o método '{method}'")),
        }
        Ok(PropValue::Null)
    }
}
