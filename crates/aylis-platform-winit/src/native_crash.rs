//! A queda nativa (num driver, numa DLL, numa biblioteca em C) no relatório de travamento: o
//! mesmo relatório do pânico ([`aylis_core::crash`]), com o erro, o módulo e a posição, entregue
//! pelo `on_crash_report` no próximo início.
//!
//! - **Windows:** o filtro das exceções que ninguém tratou, com a pilha como `módulo+posição` (o
//!   `.pdb` guardado da versão traduz em função e linha) e, só com o
//!   `ApplicationEvents.crash_minidump`, um minidump ao lado do relatório. O estouro de pilha sai
//!   sem a pilha: não sobra espaço para mais nada.
//! - **Linux e macOS:** o sinal (`SIGSEGV`, `SIGBUS`, `SIGILL`, `SIGFPE`, `SIGABRT`). Dentro do
//!   tratador quase nada é permitido: ele só escreve os números num cano, e uma thread parada à
//!   espera monta e grava o relatório. Sem minidump (o sistema já tem o próprio despejo).
//!
//! Depois de gravar, a queda segue o caminho dela: o app fecha como fecharia.

/// Liga o registro da queda nativa (uma vez, depois do `aylis_core::crash::install`).
pub fn install_native_crash_report() {
    #[cfg(any(windows, all(target_os = "linux", not(target_os = "android")), target_os = "macos"))]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(imp::install);
    }
}

#[cfg(windows)]
mod imp {
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::Win32::Foundation::{EXCEPTION_ACCESS_VIOLATION, EXCEPTION_STACK_OVERFLOW, HANDLE, HMODULE};
    use windows::Win32::System::Diagnostics::Debug::{
        AddVectoredExceptionHandler, CONTEXT, EXCEPTION_POINTERS, LPTOP_LEVEL_EXCEPTION_FILTER, MINIDUMP_EXCEPTION_INFORMATION, MINIDUMP_TYPE,
        MiniDumpWithThreadInfo, MiniDumpWithUnloadedModules, MiniDumpWriteDump, SetUnhandledExceptionFilter,
    };
    use windows::Win32::System::LibraryLoader::{GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW};
    use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId};
    use windows::core::PCWSTR;

    /// `EXCEPTION_CONTINUE_SEARCH`: o Windows segue como antes.
    const CONTINUE_SEARCH: i32 = 0;
    const MAX_FRAMES: usize = 64;

    /// Uma queda dentro do próprio registro não entra de novo.
    static IN_CRASH: AtomicBool = AtomicBool::new(false);
    /// O filtro que havia antes (o de outra biblioteca), chamado depois do nosso.
    static PREVIOUS: std::sync::OnceLock<LPTOP_LEVEL_EXCEPTION_FILTER> = std::sync::OnceLock::new();

    pub fn install() {
        // SAFETY: os dois tratadores são funções deste módulo, que duram o processo inteiro.
        unsafe {
            let _ = PREVIOUS.set(SetUnhandledExceptionFilter(Some(on_unhandled)));
            AddVectoredExceptionHandler(1, Some(on_vectored));
        }
    }

    /// Só o estouro de pilha: ele não chega ao filtro com pilha para trabalhar.
    unsafe extern "system" fn on_vectored(info: *mut EXCEPTION_POINTERS) -> i32 {
        // SAFETY: o Windows entrega ponteiros válidos durante a chamada.
        let code = unsafe { info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) }.map(|r| r.ExceptionCode);
        if code == Some(EXCEPTION_STACK_OVERFLOW) && !IN_CRASH.swap(true, Ordering::SeqCst) {
            // A pilha acabou: quem grava é outra thread, e esta só espera.
            let thread = thread_name();
            if let Ok(writer) = std::thread::Builder::new().spawn(move || save("Estouro de pilha (0xC00000FD)".into(), String::new(), String::new(), thread)) {
                let _ = writer.join();
            }
        }
        CONTINUE_SEARCH
    }

    unsafe extern "system" fn on_unhandled(info: *const EXCEPTION_POINTERS) -> i32 {
        if !IN_CRASH.swap(true, Ordering::SeqCst) {
            // SAFETY: o Windows entrega ponteiros válidos durante a chamada.
            unsafe { record(info) };
        }
        match PREVIOUS.get() {
            // SAFETY: o filtro que outra biblioteca registrou, com o mesmo argumento.
            Some(Some(previous)) => unsafe { previous(info) },
            _ => CONTINUE_SEARCH,
        }
    }

    unsafe fn record(info: *const EXCEPTION_POINTERS) {
        // SAFETY: quem chama garante os ponteiros do Windows.
        let Some(pointers) = (unsafe { info.as_ref() }) else { return };
        // SAFETY: idem.
        let Some(exception) = (unsafe { pointers.ExceptionRecord.as_ref() }) else { return };
        let mut message = format!("Queda nativa 0x{:08X}", exception.ExceptionCode.0 as u32);
        if exception.ExceptionCode == EXCEPTION_ACCESS_VIOLATION && exception.NumberParameters >= 2 {
            let access = match exception.ExceptionInformation[0] {
                1 => "escrita",
                8 => "execução",
                _ => "leitura",
            };
            message += &format!(" ({access} inválida em 0x{:X})", exception.ExceptionInformation[1]);
        }
        // SAFETY: idem.
        let stack = unsafe { pointers.ContextRecord.as_ref() }.map(walk).unwrap_or_default();
        let backtrace: String = stack.into_iter().enumerate().map(|(i, a)| format!("{i:4}: {}\n", module_offset(a))).collect();
        let report = save(message, module_offset(exception.ExceptionAddress as usize), backtrace, thread_name());
        // Por último: se o minidump cair, o texto já está no disco.
        if let Some(report) = report.filter(|_| aylis_core::crash::minidump()) {
            dump(info, &report.with_extension("dmp"));
        }
    }

    fn save(message: String, location: String, backtrace: String, thread: String) -> Option<std::path::PathBuf> {
        aylis_core::crash::save_native(message, location, backtrace, thread)
    }

    /// As threads, os módulos e as pilhas; sem a memória do heap.
    fn dump(info: *const EXCEPTION_POINTERS, path: &Path) {
        let Ok(file) = std::fs::File::create(path) else { return };
        // SAFETY: o arquivo fica aberto durante a chamada, e os ponteiros são os da exceção.
        let written = unsafe {
            let exception = MINIDUMP_EXCEPTION_INFORMATION { ThreadId: GetCurrentThreadId(), ExceptionPointers: info.cast_mut(), ClientPointers: false.into() };
            let kind = MINIDUMP_TYPE(MiniDumpWithThreadInfo.0 | MiniDumpWithUnloadedModules.0);
            MiniDumpWriteDump(GetCurrentProcess(), GetCurrentProcessId(), HANDLE(file.as_raw_handle()), kind, Some(&exception), None, None)
        };
        drop(file);
        if written.is_err() {
            let _ = std::fs::remove_file(path);
        }
    }

    fn thread_name() -> String {
        // SAFETY: só lê o número desta thread.
        std::thread::current().name().map_or_else(|| format!("id {}", unsafe { GetCurrentThreadId() }), str::to_string)
    }

    /// A pilha a partir do estado do processador na queda (as tabelas do próprio Windows).
    #[cfg(target_arch = "x86_64")]
    fn walk(start: &CONTEXT) -> Vec<usize> {
        use windows::Win32::System::Diagnostics::Debug::{RtlLookupFunctionEntry, RtlVirtualUnwind, UNW_FLAG_NHANDLER};
        let mut context = *start;
        let mut out = Vec::new();
        while out.len() < MAX_FRAMES && context.Rip != 0 {
            out.push(context.Rip as usize);
            let mut base = 0u64;
            // SAFETY: consulta as tabelas do módulo do endereço; sem nenhuma, volta nulo.
            let function = unsafe { RtlLookupFunctionEntry(context.Rip, &mut base, None) };
            if function.is_null() {
                // Uma função sem quadro só no topo (ou o salto para um endereço inválido): o
                // retorno está no começo da pilha. Mais abaixo, a pilha não é confiável.
                if out.len() > 1 || context.Rsp == 0 || context.Rsp % 8 != 0 {
                    break;
                }
                // SAFETY: o topo da pilha da thread que caiu, alinhado e mapeado (não foi estouro).
                context.Rip = unsafe { *(context.Rsp as *const u64) };
                context.Rsp += 8;
                continue;
            }
            let (mut handler, mut frame) = (std::ptr::null_mut(), 0u64);
            // SAFETY: a função e a base vieram da consulta acima, e o contexto é uma cópia local.
            unsafe { RtlVirtualUnwind(UNW_FLAG_NHANDLER, base, context.Rip, function, &mut context, &mut handler, &mut frame, None) };
        }
        out
    }

    #[cfg(not(target_arch = "x86_64"))]
    fn walk(_: &CONTEXT) -> Vec<usize> {
        let _ = MAX_FRAMES;
        Vec::new()
    }

    /// `driver.dll+0x1A2B`: o módulo do endereço e a posição dentro dele.
    fn module_offset(address: usize) -> String {
        let mut module = HMODULE::default();
        // SAFETY: o endereço só é procurado na lista de módulos, sem ser lido.
        let found = unsafe {
            GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(address as *const u16), &mut module)
        };
        if found.is_err() || module.is_invalid() {
            return format!("0x{address:X} (fora de módulo)");
        }
        let mut buffer = [0u16; 512];
        // SAFETY: o buffer é local e o tamanho vai junto.
        let length = unsafe { GetModuleFileNameW(Some(module), &mut buffer) } as usize;
        let path = String::from_utf16_lossy(&buffer[..length]);
        format!("{}+0x{:X}", path.rsplit(['\\', '/']).next().unwrap_or("?"), address - module.0 as usize)
    }
}

#[cfg(any(all(target_os = "linux", not(target_os = "android")), target_os = "macos"))]
mod imp {
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

    const SIGNALS: [libc::c_int; 5] = [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE, libc::SIGABRT];
    /// Os números que o tratador manda: o sinal, o endereço do erro, a instrução e a thread.
    type Facts = [usize; 4];

    static IN_CRASH: AtomicBool = AtomicBool::new(false);
    /// O cano para a thread que grava e o da resposta dela.
    static ASK: AtomicI32 = AtomicI32::new(-1);
    static ANSWER: AtomicI32 = AtomicI32::new(-1);
    /// O que havia em cada sinal antes (o do Rust avisa o estouro de pilha).
    static PREVIOUS: std::sync::OnceLock<[libc::sigaction; SIGNALS.len()]> = std::sync::OnceLock::new();

    fn pipe() -> Option<[libc::c_int; 2]> {
        let mut ends = [0; 2];
        // SAFETY: o sistema preenche os dois números; o `FD_CLOEXEC` não deixa irem aos filhos.
        unsafe {
            if libc::pipe(ends.as_mut_ptr()) != 0 {
                return None;
            }
            for end in ends {
                libc::fcntl(end, libc::F_SETFD, libc::FD_CLOEXEC);
            }
        }
        Some(ends)
    }

    pub fn install() {
        let (Some(ask), Some(answer)) = (pipe(), pipe()) else { return };
        let writer = std::thread::Builder::new().name("aylis-crash".into()).spawn(move || {
            let mut facts: Facts = [0; 4];
            // SAFETY: lê do cano para o vetor local, no tamanho dele; fica parada até a queda.
            let read = unsafe { libc::read(ask[0], facts.as_mut_ptr().cast(), size_of::<Facts>()) };
            if read == size_of::<Facts>() as isize {
                record(facts);
                // SAFETY: um byte local, para o cano que o tratador espera.
                unsafe { libc::write(answer[1], [1u8].as_ptr().cast(), 1) };
            }
        });
        if writer.is_err() {
            return;
        }
        ASK.store(ask[1], Ordering::SeqCst);
        ANSWER.store(answer[0], Ordering::SeqCst);
        // SAFETY: as estruturas são só de números (zeradas valem); o tratador é deste módulo e usa
        // a pilha alternativa, que o Rust liga em cada thread.
        unsafe {
            let mut previous: [libc::sigaction; SIGNALS.len()] = std::mem::zeroed();
            for (signal, old) in SIGNALS.iter().zip(previous.iter_mut()) {
                libc::sigaction(*signal, std::ptr::null(), old);
            }
            let _ = PREVIOUS.set(previous);
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = on_signal as *const () as usize;
            action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            for signal in SIGNALS {
                libc::sigaction(signal, &action, std::ptr::null_mut());
            }
        }
    }

    /// Só chamadas permitidas num tratador: `write`, `poll` e `sigaction`.
    extern "C" fn on_signal(signal: libc::c_int, info: *mut libc::siginfo_t, context: *mut libc::c_void) {
        // SAFETY: o sistema entrega o `info` e o `context` válidos; os canos e o tratador
        // anterior foram guardados antes de este entrar.
        unsafe {
            if !IN_CRASH.swap(true, Ordering::SeqCst) {
                let facts: Facts = [signal as usize, (*info).si_addr() as usize, instruction(context), thread()];
                libc::write(ASK.load(Ordering::SeqCst), facts.as_ptr().cast(), size_of::<Facts>());
                let mut wait = libc::pollfd { fd: ANSWER.load(Ordering::SeqCst), events: libc::POLLIN, revents: 0 };
                libc::poll(&mut wait, 1, 3000);
            }
            // Volta o de antes e sai: a instrução repete o erro e segue o caminho normal.
            if let (Some(previous), Some(i)) = (PREVIOUS.get(), SIGNALS.iter().position(|s| *s == signal)) {
                libc::sigaction(signal, &previous[i], std::ptr::null_mut());
                // Mandado por fora (`kill`, `abort`): não há instrução que repita.
                if (*info).si_code <= 0 || signal == libc::SIGABRT {
                    libc::raise(signal);
                }
            }
        }
    }

    unsafe fn instruction(context: *mut libc::c_void) -> usize {
        // SAFETY: quem chama garante o contexto do sinal.
        let context = unsafe { &*context.cast::<libc::ucontext_t>() };
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        return context.uc_mcontext.gregs[libc::REG_RIP as usize] as usize;
        #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
        return context.uc_mcontext.pc as usize;
        // SAFETY: no macOS os registradores ficam num ponteiro, válido durante o sinal.
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        return unsafe { (*context.uc_mcontext).__ss.__pc as usize };
        // SAFETY: idem.
        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        return unsafe { (*context.uc_mcontext).__ss.__rip as usize };
        #[allow(unreachable_code)]
        {
            let _ = context;
            0
        }
    }

    fn thread() -> usize {
        #[cfg(target_os = "linux")]
        // SAFETY: só lê o número desta thread.
        return unsafe { libc::syscall(libc::SYS_gettid) as usize };
        #[allow(unreachable_code)]
        0
    }

    fn record([signal, address, instruction, thread]: Facts) {
        let name = match signal as libc::c_int {
            libc::SIGSEGV => "SIGSEGV",
            libc::SIGBUS => "SIGBUS",
            libc::SIGILL => "SIGILL",
            libc::SIGFPE => "SIGFPE",
            _ => "SIGABRT",
        };
        let message = if signal as libc::c_int == libc::SIGABRT { format!("Queda nativa {name}") } else { format!("Queda nativa {name} (endereço 0x{address:X})") };
        let thread = std::fs::read_to_string(format!("/proc/self/task/{thread}/comm")).map(|t| t.trim().to_string()).unwrap_or_default();
        aylis_core::crash::save_native(message, module_offset(instruction), String::new(), thread);
    }

    /// `libdriver.so+0x1a2b`.
    fn module_offset(address: usize) -> String {
        // SAFETY: a estrutura é só de ponteiros (zerada vale); o sistema preenche a do endereço,
        // e o nome dela dura enquanto o módulo estiver carregado.
        unsafe {
            let mut info: libc::Dl_info = std::mem::zeroed();
            if libc::dladdr(address as *const libc::c_void, &mut info) == 0 || info.dli_fname.is_null() {
                return format!("0x{address:X} (fora de módulo)");
            }
            let path = std::ffi::CStr::from_ptr(info.dli_fname).to_string_lossy();
            format!("{}+0x{:X}", path.rsplit('/').next().unwrap_or("?"), address - info.dli_fbase as usize)
        }
    }
}
