//! Onde os anexos ficam: um arquivo por anexo e o índice num `index.jsonl` (uma linha por envio ou
//! exclusão, sempre no fim), carregado na memória ao abrir. Num sistema de verdade o índice
//! estaria no banco; o resto seria igual.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::ops::Bound;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use ring::digest;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

/// Quanto se lê da rede por vez.
const PIECE: usize = 256 * 1024;

/// Um anexo guardado.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    pub id: String,
    /// O nome que quem enviou deu: só para mostrar, nunca vira caminho.
    pub name: String,
    pub size: u64,
    /// Para quem envia e quem baixa conferir que chegou inteiro.
    pub sha256: String,
    pub owner: String,
    /// Milissegundos desde 1970 (UTC).
    pub sent_at: u64,
}

/// Uma linha do índice.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Entry {
    Added(Attachment),
    Removed(String),
}

/// A pasta dos anexos, dividida por todas as rotas (cada uma na sua thread).
pub struct Storage {
    files: PathBuf,
    partial: PathBuf,
    /// Pelo código, que começa pela hora do envio: já fica na ordem.
    items: RwLock<BTreeMap<String, Attachment>>,
    /// Quem grava no índice; um por vez. Nunca é travado com o `items` já travado.
    index: Mutex<File>,
    /// Enquanto aberto, outra cópia do programa não usa a mesma pasta.
    _lock: File,
}

impl Storage {
    pub fn open(dir: &Path) -> io::Result<Self> {
        let (files, partial) = (dir.join("files"), dir.join("partial"));
        fs::create_dir_all(&files)?;
        fs::create_dir_all(&partial)?;
        let lock = File::create(dir.join("in-use.lock"))?;
        lock.try_lock().map_err(|e| io::Error::other(format!("a pasta {} está em uso por outra cópia do programa ({e})", dir.display())))?;
        // O que sobrou de envios interrompidos por uma queda.
        for left in fs::read_dir(&partial)? {
            fs::remove_file(left?.path())?;
        }
        let path = dir.join("index.jsonl");
        let items = load(&path)?;
        Ok(Self { files, partial, items: RwLock::new(items), index: Mutex::new(OpenOptions::new().append(true).open(path)?), _lock: lock })
    }

    /// Guarda o que vier do `content`, aos pedaços. O anexo só existe depois de inteiro no disco: um
    /// envio interrompido é um erro aqui, e o pedaço que chegou é apagado.
    pub fn add(&self, name: &str, owner: &str, mut content: impl Read) -> io::Result<Attachment> {
        let sent_at = now();
        let id = new_id(sent_at)?;
        let partial = Partial(self.partial.join(&id));
        let mut file = File::create(&partial.0)?;
        let mut hash = digest::Context::new(&digest::SHA256);
        let mut piece = vec![0; PIECE];
        let mut size = 0;
        loop {
            let n = match content.read(&mut piece) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            hash.update(&piece[..n]);
            file.write_all(&piece[..n])?;
            size += n as u64;
        }
        file.sync_all()?;
        drop(file);

        let path = self.path(&id);
        fs::create_dir_all(path.parent().unwrap_or(&self.files))?;
        fs::rename(&partial.0, &path)?;
        let item = Attachment { id: id.clone(), name: display_name(name), size, sha256: hex(hash.finish().as_ref()), owner: owner.into(), sent_at };
        if let Err(e) = self.record(&Entry::Added(item.clone()), |items| items.insert(id, item.clone())) {
            let _ = fs::remove_file(&path);
            return Err(e);
        }
        Ok(item)
    }

    pub fn get(&self, id: &str) -> Option<Attachment> {
        self.items.read().unwrap_or_else(|e| e.into_inner()).get(id).cloned()
    }

    /// O arquivo do anexo, para ler.
    pub fn open_file(&self, item: &Attachment) -> io::Result<File> {
        File::open(self.path(&item.id))
    }

    /// Do mais novo ao mais antigo, a partir do seguinte ao `before`, só os que têm `search` no nome.
    pub fn list(&self, search: &str, before: Option<&str>, limit: usize) -> Vec<Attachment> {
        let search = search.to_lowercase();
        let until = before.map_or(Bound::Unbounded, Bound::Excluded);
        let items = self.items.read().unwrap_or_else(|e| e.into_inner());
        items.range::<str, _>((Bound::Unbounded, until)).rev().map(|(_, a)| a).filter(|a| search.is_empty() || a.name.to_lowercase().contains(&search)).take(limit).cloned().collect()
    }

    /// `false`: não existia (ou outro pedido o apagou antes).
    pub fn remove(&self, id: &str) -> io::Result<bool> {
        if self.record(&Entry::Removed(id.into()), |items| items.remove(id))?.is_none() {
            return Ok(false);
        }
        // Quem já está baixando termina: o sistema só tira o arquivo depois do último leitor.
        fs::remove_file(self.path(id))?;
        Ok(true)
    }

    /// Grava a linha no índice e só então muda a memória.
    fn record<T>(&self, entry: &Entry, change: impl FnOnce(&mut BTreeMap<String, Attachment>) -> T) -> io::Result<T> {
        let mut index = self.index.lock().unwrap_or_else(|e| e.into_inner());
        if !matches!(entry, Entry::Removed(id) if self.get(id).is_none()) {
            let mut line = serde_json::to_vec(entry)?;
            line.push(b'\n');
            index.write_all(&line)?;
            index.sync_data()?;
        }
        Ok(change(&mut self.items.write().unwrap_or_else(|e| e.into_inner())))
    }

    /// Em 256 pastas, pelo fim do código (sorteado): nenhuma fica com arquivos demais.
    fn path(&self, id: &str) -> PathBuf {
        self.files.join(&id[id.len() - 2..]).join(id)
    }
}

/// Um envio em andamento: some se não chegar ao fim.
struct Partial(PathBuf);

impl Drop for Partial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Lê o índice e o regrava se houver o que limpar: anexos apagados, ou a última linha pela metade
/// (faltou energia na gravação).
fn load(path: &Path) -> io::Result<BTreeMap<String, Attachment>> {
    let mut items = BTreeMap::new();
    let mut clean = path.exists();
    if clean {
        let mut lines = BufReader::new(File::open(path)?);
        let mut line = Vec::new();
        while lines.read_until(b'\n', &mut line)? > 0 {
            match serde_json::from_slice(&line) {
                Ok(Entry::Added(item)) if line.ends_with(b"\n") => {
                    items.insert(item.id.clone(), item);
                }
                Ok(Entry::Removed(id)) => {
                    items.remove(&id);
                    clean = false;
                }
                _ if !line.ends_with(b"\n") => clean = false,
                _ => return Err(io::Error::other(format!("{}: linha que não é do índice", path.display()))),
            }
            line.clear();
        }
    }
    if !clean {
        let new = path.with_extension("new");
        let mut file = io::BufWriter::new(File::create(&new)?);
        for item in items.values() {
            serde_json::to_writer(&mut file, &Entry::Added(item.clone()))?;
            file.write_all(b"\n")?;
        }
        file.into_inner().map_err(|e| e.into_error())?.sync_all()?;
        fs::rename(new, path)?;
    }
    Ok(items)
}

/// A hora e 10 bytes sorteados: em ordem de envio, sem repetir e sem dar para adivinhar.
fn new_id(now: u64) -> io::Result<String> {
    Ok(format!("{now:012x}{}", hex(&random::<10>()?)))
}

/// O nome sem pasta nem caracteres de controle.
fn display_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = last.chars().filter(|c| !c.is_control()).collect();
    if clean.trim().is_empty() { "anexo".into() } else { clean.trim().into() }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new().fill(&mut bytes).map_err(|_| io::Error::other("o sistema não sorteou"))?;
    Ok(bytes)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
