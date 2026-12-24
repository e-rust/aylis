//! Os arquivos virtuais no Linux: uma pasta do FUSE com os arquivos oferecidos, cujos caminhos vão
//! para a área de transferência como os de qualquer arquivo. O gerenciador de arquivos os copia
//! sem saber da diferença, e o conteúdo é pedido ao app nessa hora. É o único jeito que vale para
//! todos: os protocolos de arquivo prometido do X11 e do Wayland só alguns gerenciadores entendem.
//!
//! Precisa do `/dev/fuse` e do `fusermount3` (o pacote `fuse3`, que o GNOME e o KDE já trazem). Uma
//! pasta por vez: a cópia nova desmonta a anterior.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use aylis_core::virtual_files::{VirtualFile, VirtualFileSource, checked_files};
use fuser::{BackgroundSession, Errno, FileAttr, FileHandle, FileType, Filesystem, FopenFlags, Generation, INodeNo, LockOwner, MountOption, OpenFlags, ReplyAttr, ReplyData, ReplyDirectory, ReplyEmpty, ReplyEntry, ReplyOpen, Request};

/// O FUSE está aqui: o aparelho e o programa que monta sem ser administrador.
pub(crate) fn available() -> bool {
    use std::sync::OnceLock;
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        let helper = |name: &str| std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()));
        Path::new("/dev/fuse").exists() && (helper("fusermount3") || helper("fusermount"))
    })
}

struct Node {
    file: VirtualFile,
    /// O índice na lista da origem (`None`: uma pasta que ela não disse).
    index: Option<usize>,
    parent: u64,
    name: String,
    children: Vec<u64>,
}

/// A árvore: o nó `i` tem o número `i + 1`, e o primeiro é a raiz.
struct Tree(Vec<Node>);

impl Tree {
    fn new(files: Vec<(Option<usize>, VirtualFile)>) -> Self {
        let mut nodes = vec![Node { file: VirtualFile::dir(""), index: None, parent: 1, name: String::new(), children: Vec::new() }];
        let mut by_path: HashMap<String, u64> = HashMap::from([(String::new(), 1)]);
        for (index, file) in files {
            let (dir, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
            let (parent, name) = (by_path.get(dir).copied().unwrap_or(1), name.to_string());
            let ino = nodes.len() as u64 + 1;
            by_path.insert(file.path.clone(), ino);
            nodes[parent as usize - 1].children.push(ino);
            nodes.push(Node { file, index, parent, name, children: Vec::new() });
        }
        Tree(nodes)
    }

    fn get(&self, ino: INodeNo) -> Option<&Node> {
        self.0.get((ino.0 as usize).checked_sub(1)?)
    }

    fn find(&self, parent: INodeNo, name: &OsStr) -> Option<u64> {
        let name = name.to_str()?;
        self.get(parent)?.children.iter().copied().find(|&c| self.0[c as usize - 1].name == name)
    }

    /// Os caminhos do primeiro nível, os que se copiam.
    fn top(&self, root: &Path) -> Vec<PathBuf> {
        self.0[0].children.iter().map(|&c| root.join(&self.0[c as usize - 1].name)).collect()
    }
}

/// Uma leitura aberta: onde ela está, para a sequência não reabrir a origem.
struct Reading {
    at: u64,
    reader: Box<dyn Read + Send>,
}

struct Files {
    tree: Tree,
    source: Arc<dyn VirtualFileSource>,
    open: Mutex<HashMap<u64, Arc<Mutex<Option<Reading>>>>>,
    next: AtomicU64,
    owner: (u32, u32),
}

/// Os nomes e os tamanhos não mudam enquanto a pasta existe.
const TTL: Duration = Duration::from_secs(60);

impl Files {
    fn attr(&self, ino: u64) -> Option<FileAttr> {
        let node = self.tree.get(INodeNo(ino))?;
        let time = node.file.modified.unwrap_or(UNIX_EPOCH);
        let dir = node.file.is_dir;
        let size = if dir { 0 } else { node.file.size };
        Some(FileAttr {
            ino: INodeNo(ino),
            size,
            blocks: size.div_ceil(512),
            atime: time,
            mtime: time,
            ctime: time,
            crtime: time,
            kind: if dir { FileType::Directory } else { FileType::RegularFile },
            perm: if dir { 0o500 } else { 0o400 },
            nlink: 1,
            uid: self.owner.0,
            gid: self.owner.1,
            rdev: 0,
            blksize: 4096,
            flags: 0,
        })
    }

    fn read_at(&self, index: usize, handle: u64, offset: u64, size: usize) -> std::io::Result<Vec<u8>> {
        let slot = self.open.lock().ok().and_then(|o| o.get(&handle).cloned()).ok_or(std::io::ErrorKind::NotFound)?;
        let mut slot = slot.lock().map_err(|_| std::io::ErrorKind::Other)?;
        let mut reading = match slot.take().filter(|r| r.at == offset) {
            Some(r) => r,
            None => Reading { at: offset, reader: self.source.open(index, offset)? },
        };
        let mut out = Vec::with_capacity(size);
        reading.reader.by_ref().take(size as u64).read_to_end(&mut out)?;
        reading.at += out.len() as u64;
        *slot = Some(reading);
        Ok(out)
    }
}

impl Filesystem for Files {
    fn lookup(&self, _: &Request, parent: INodeNo, name: &OsStr, reply: ReplyEntry) {
        match self.tree.find(parent, name).and_then(|ino| self.attr(ino)) {
            Some(attr) => reply.entry(&TTL, &attr, Generation(0)),
            None => reply.error(Errno::ENOENT),
        }
    }

    fn getattr(&self, _: &Request, ino: INodeNo, _: Option<FileHandle>, reply: ReplyAttr) {
        match self.attr(ino.0) {
            Some(attr) => reply.attr(&TTL, &attr),
            None => reply.error(Errno::ENOENT),
        }
    }

    fn open(&self, _: &Request, _: INodeNo, _: OpenFlags, _: bool, reply: ReplyOpen) {
        let handle = self.next.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut open) = self.open.lock() {
            open.insert(handle, Arc::default());
        }
        reply.opened(FileHandle(handle), FopenFlags::empty());
    }

    fn read(&self, _: &Request, ino: INodeNo, handle: FileHandle, offset: u64, size: u32, _: OpenFlags, _: Option<LockOwner>, reply: ReplyData) {
        let Some(index) = self.tree.get(ino).and_then(|n| n.index) else { return reply.error(Errno::ENOENT) };
        match self.read_at(index, handle.0, offset, size as usize) {
            Ok(bytes) => reply.data(&bytes),
            Err(e) => {
                aylis_core::stderr_line!("aylis: arquivos virtuais: {e}");
                reply.error(Errno::EIO);
            }
        }
    }

    fn release(&self, _: &Request, _: INodeNo, handle: FileHandle, _: OpenFlags, _: Option<LockOwner>, _: bool, reply: ReplyEmpty) {
        if let Ok(mut open) = self.open.lock() {
            open.remove(&handle.0);
        }
        reply.ok();
    }

    fn readdir(&self, _: &Request, ino: INodeNo, _: FileHandle, offset: u64, mut reply: ReplyDirectory) {
        let Some(node) = self.tree.get(ino) else { return reply.error(Errno::ENOENT) };
        let own = [(ino.0, FileType::Directory, "."), (node.parent, FileType::Directory, "..")];
        let children = node.children.iter().map(|&c| {
            let child = &self.tree.0[c as usize - 1];
            (c, if child.file.is_dir { FileType::Directory } else { FileType::RegularFile }, child.name.as_str())
        });
        for (i, (ino, kind, name)) in own.into_iter().chain(children).enumerate().skip(offset as usize) {
            if reply.add(INodeNo(ino), i as u64 + 1, kind, name) {
                break;
            }
        }
        reply.ok();
    }
}

/// A pasta montada; ao cair, desmonta e some.
struct Mounted {
    session: Option<BackgroundSession>,
    root: PathBuf,
    paths: Vec<PathBuf>,
}

impl Drop for Mounted {
    fn drop(&mut self) {
        drop(self.session.take());
        // Só a pasta vazia: montada ainda (em uso), o `remove_dir` recusa.
        let _ = std::fs::remove_dir(&self.root);
    }
}

/// `$XDG_RUNTIME_DIR/aylis-files`: só do usuário, e o sistema a limpa ao sair da conta.
fn base() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty())?).join("aylis-files");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Desmonta o que sobrou de um app do Aylis que caiu (`<processo>-<número>`).
fn clean_stale(base: &Path) {
    for entry in std::fs::read_dir(base).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(pid) = name.split_once('-').and_then(|(pid, _)| pid.parse::<u32>().ok()) else { continue };
        if !Path::new(&format!("/proc/{pid}")).exists() {
            for tool in ["fusermount3", "fusermount"] {
                if std::process::Command::new(tool).args(["-u", "-z"]).arg(entry.path()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()) {
                    break;
                }
            }
            let _ = std::fs::remove_dir(entry.path());
        }
    }
}

fn mount(source: Arc<dyn VirtualFileSource>) -> Result<Mounted, String> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let tree = Tree::new(checked_files(&*source).map_err(|e| e.to_string())?);
    let base = base().ok_or_else(aylis_core::virtual_files::unsupported)?;
    clean_stale(&base);
    let root = base.join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let paths = tree.top(&root);
    // SAFETY: só leem o usuário e o grupo deste processo.
    let owner = unsafe { (libc::getuid(), libc::getgid()) };
    let files = Files { tree, source, open: Mutex::default(), next: AtomicU64::new(1), owner };
    let mut config = fuser::Config::default();
    config.mount_options = vec![MountOption::RO, MountOption::NoExec, MountOption::NoSuid, MountOption::NoDev, MountOption::FSName("aylis".into())];
    // Uma leitura lenta (a rede) não segura a lista nem os outros arquivos.
    config.n_threads = Some(4);
    match fuser::spawn_mount(files, &root, &config) {
        Ok(session) => Ok(Mounted { session: Some(session), root, paths }),
        Err(e) => {
            let _ = std::fs::remove_dir(&root);
            Err(format!("{} ({e})", aylis_core::virtual_files::unsupported()))
        }
    }
}

/// Põe os arquivos na área de transferência.
pub(crate) fn copy(source: Arc<dyn VirtualFileSource>) -> Result<(), String> {
    static CURRENT: Mutex<Option<Mounted>> = Mutex::new(None);
    if !available() {
        return Err(aylis_core::virtual_files::unsupported());
    }
    let mounted = mount(source)?;
    crate::clipboard::set_file_list(&mounted.paths)?;
    let old = CURRENT.lock().ok().and_then(|mut c| c.replace(mounted));
    // Desmontar pode esperar quem ainda copia da anterior: fora da thread da tela.
    if let Some(old) = old {
        let _ = std::thread::Builder::new().name("aylis-files".into()).spawn(move || drop(old));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aylis_core::virtual_files::DiskFiles;

    /// A pasta montada de verdade: lista, lê inteiro e aos pedaços, e some no fim.
    #[test]
    fn the_folder_shows_and_reads_the_files() {
        if !available() || base().is_none() {
            eprintln!("sem FUSE: pulado");
            return;
        }
        let from = std::env::temp_dir().join(format!("aylis-virtual-linux-{}", std::process::id()));
        let big: Vec<u8> = (0..700_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&from, &big).unwrap();
        let mut disk = DiskFiles::new();
        disk.push("pasta/sub/grande.bin", &from).unwrap();
        disk.push("solto.bin", &from).unwrap();
        let mounted = mount(Arc::new(disk)).unwrap();
        let root = mounted.root.clone();
        let mut names: Vec<_> = std::fs::read_dir(&root).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        assert_eq!(names, ["pasta", "solto.bin"]);
        assert_eq!(mounted.paths, [root.join("pasta"), root.join("solto.bin")]);
        let whole = std::fs::read(root.join("pasta/sub/grande.bin")).unwrap();
        use std::os::unix::fs::FileExt;
        let mut piece = [0u8; 100];
        std::fs::File::open(root.join("solto.bin")).unwrap().read_exact_at(&mut piece, 654_321).unwrap();
        assert!(std::fs::write(root.join("novo.txt"), b"x").is_err(), "só leitura");
        drop(mounted);
        std::fs::remove_file(&from).unwrap();
        assert_eq!(whole, big);
        assert_eq!(piece[..], big[654_321..654_421]);
        assert!(!root.exists());
    }
}
