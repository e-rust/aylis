//! Arquivos virtuais na área de transferência e no arrasto: o app oferece os nomes e os tamanhos,
//! e o conteúdo só é lido quando a pessoa cola ou solta (o que está noutra máquina, num zip, num
//! banco). Quem usa por componente é o `VirtualFiles`; a plataforma implementa em
//! [`DesktopService`](crate::DesktopService).

use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::time::SystemTime;

use crate::{ComponentId, Ui};

/// Um arquivo (ou uma pasta) oferecido.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VirtualFile {
    /// O caminho que ele terá no destino, com `/` entre as pastas (`fotos/praia.jpg`).
    pub path: String,
    /// Uma pasta. As pastas do caminho de um arquivo não precisam ser ditas.
    pub is_dir: bool,
    /// O tamanho em bytes: o destino o usa no progresso e para reservar o espaço.
    pub size: u64,
    pub modified: Option<SystemTime>,
}

impl VirtualFile {
    pub fn file(path: impl Into<String>, size: u64) -> Self {
        Self { path: path.into(), size, ..Self::default() }
    }

    pub fn dir(path: impl Into<String>) -> Self {
        Self { path: path.into(), is_dir: true, ..Self::default() }
    }
}

/// De onde vêm os arquivos. O sistema chama em threads dele, várias ao mesmo tempo: nada aqui
/// toca na tela.
pub trait VirtualFileSource: Send + Sync {
    /// A lista. Pode ser buscada só agora (chamada uma vez, na primeira vez que o destino pede).
    fn files(&self) -> io::Result<Vec<VirtualFile>>;
    /// O conteúdo do arquivo `index` da lista, a partir do byte `offset`.
    fn open(&self, index: usize, offset: u64) -> io::Result<Box<dyn Read + Send>>;
}

/// Arquivos do disco oferecidos com outro nome ou dentro de outra pasta.
#[derive(Clone, Debug, Default)]
pub struct DiskFiles(Vec<(VirtualFile, std::path::PathBuf)>);

impl DiskFiles {
    pub fn new() -> Self {
        Self::default()
    }

    /// Acrescenta o arquivo `source`, que será colado como `path`.
    pub fn push(&mut self, path: impl Into<String>, source: impl Into<std::path::PathBuf>) -> io::Result<()> {
        let source = source.into();
        let meta = std::fs::metadata(&source)?;
        self.0.push((VirtualFile { path: path.into(), is_dir: meta.is_dir(), size: if meta.is_dir() { 0 } else { meta.len() }, modified: meta.modified().ok() }, source));
        Ok(())
    }
}

impl VirtualFileSource for DiskFiles {
    fn files(&self) -> io::Result<Vec<VirtualFile>> {
        Ok(self.0.iter().map(|(f, _)| f.clone()).collect())
    }

    fn open(&self, index: usize, offset: u64) -> io::Result<Box<dyn Read + Send>> {
        let (_, source) = self.0.get(index).ok_or(io::ErrorKind::NotFound)?;
        let mut file = std::fs::File::open(source)?;
        file.seek(SeekFrom::Start(offset))?;
        Ok(Box::new(file))
    }
}

/// A lista pronta para o destino: os nomes conferidos (sem `..`, sem caminho absoluto, sem repetir)
/// e as pastas do caminho antes do que está dentro delas. Cada item com o índice na lista da
/// origem (`None`: a pasta que ela não disse).
pub fn checked_files(source: &dyn VirtualFileSource) -> io::Result<Vec<(Option<usize>, VirtualFile)>> {
    let mut out: Vec<(Option<usize>, VirtualFile)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (index, mut file) in source.files()?.into_iter().enumerate() {
        file.path = file.path.replace('\\', "/").trim_end_matches('/').to_string();
        let bad = |p: &str| p.is_empty() || p == "." || p == ".." || p.contains(['\0', ':']);
        if file.path.split('/').any(bad) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("o nome '{}' não serve para um arquivo", file.path)));
        }
        for (at, _) in file.path.match_indices('/') {
            let dir = &file.path[..at];
            if seen.insert(dir.to_string()) {
                out.push((None, VirtualFile::dir(dir)));
            }
        }
        if seen.insert(file.path.clone()) {
            out.push((Some(index), file));
        }
    }
    Ok(out)
}

/// O que sai da janela num arrasto.
#[derive(Clone)]
pub enum DraggedFiles {
    /// Arquivos do disco.
    Paths(Vec<String>),
    Virtual(Arc<dyn VirtualFileSource>),
}

/// O que o sistema aceita de arquivos virtuais.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VirtualFilesSupport {
    pub clipboard: bool,
    pub drag: bool,
}

impl Ui {
    /// O que este sistema aceita. Onde não aceita, o app grava no disco antes e usa os caminhos
    /// ([`crate::clipboard::set_files`], [`Ui::begin_drag_files`]).
    pub fn virtual_files_support(&self) -> VirtualFilesSupport {
        self.services().desktop.as_ref().map(|d| d.virtual_files_support()).unwrap_or_default()
    }

    /// Copia os arquivos para a área de transferência, no lugar do que estava. O app precisa
    /// continuar aberto até a pessoa colar.
    pub fn copy_virtual_files(&mut self, source: Arc<dyn VirtualFileSource>) -> Result<(), String> {
        match self.services_mut().desktop.as_mut() {
            Some(d) => d.copy_virtual_files(source),
            None => Err(unsupported()),
        }
    }

    /// Como o [`Ui::begin_drag_files`], com arquivos virtuais.
    pub fn begin_drag_virtual_files(&mut self, control: ComponentId, source: Arc<dyn VirtualFileSource>) -> Result<(), String> {
        if !self.virtual_files_support().drag {
            return Err(unsupported());
        }
        self.begin_drag_out(control, DraggedFiles::Virtual(source));
        Ok(())
    }
}

/// A mensagem do sistema que não aceita arquivos virtuais.
pub fn unsupported() -> String {
    crate::messages::t("Este sistema não aceita arquivos virtuais: grave os arquivos no disco antes.")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Names(&'static [&'static str]);

    impl VirtualFileSource for Names {
        fn files(&self) -> io::Result<Vec<VirtualFile>> {
            Ok(self.0.iter().map(|n| VirtualFile::file(*n, 1)).collect())
        }
        fn open(&self, _: usize, _: u64) -> io::Result<Box<dyn Read + Send>> {
            Ok(Box::new(io::empty()))
        }
    }

    #[test]
    fn folders_come_before_what_is_inside() {
        let list = checked_files(&Names(&["a/b/c.txt", "a\\d.txt", "e.txt"])).unwrap();
        let paths: Vec<_> = list.iter().map(|(i, f)| (*i, f.path.as_str(), f.is_dir)).collect();
        assert_eq!(paths, [(None, "a", true), (None, "a/b", true), (Some(0), "a/b/c.txt", false), (Some(1), "a/d.txt", false), (Some(2), "e.txt", false)]);
    }

    #[test]
    fn a_name_never_leaves_the_destination() {
        for bad in ["../x", "/etc/x", "C:/x", "a//b", "", "a/../../x"] {
            assert!(checked_files(&Names(Box::leak(Box::new([Box::leak(bad.to_string().into_boxed_str()) as &str])))).is_err(), "{bad}");
        }
    }

    #[test]
    fn disk_files_read_from_the_offset() {
        let path = std::env::temp_dir().join(format!("aylis-virtual-{}", std::process::id()));
        std::fs::write(&path, b"0123456789").unwrap();
        let mut files = DiskFiles::new();
        files.push("outro/nome.txt", &path).unwrap();
        assert_eq!(files.files().unwrap()[0].size, 10);
        let mut text = String::new();
        files.open(0, 7).unwrap().read_to_string(&mut text).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(text, "789");
        assert!(files.open(1, 0).is_err());
    }
}
