//! O [`VirtualFiles`]: copiar e arrastar para fora arquivos cujo conteúdo só é lido na hora.

use std::sync::Arc;

use aylis_core::prop::PropKind;
use aylis_core::virtual_files::{DiskFiles, VirtualFileSource};
use aylis_core::{Component, ComponentId, EventArgs, EventCtx, MethodInfo, PropValue, properties};

/// O registro de um arquivo oferecido (o `files` do `VirtualFiles`).
pub const VIRTUAL_FILE_ITEM: aylis_core::RecordInfo = aylis_core::RecordInfo {
    name: "VirtualFileItem",
    fields: &[("path", PropKind::String), ("source", PropKind::String)],
};

/// Um arquivo oferecido: o caminho que terá no destino (`fotos/praia.jpg`) e de onde vem no disco.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct VirtualFileItem {
    pub path: String,
    pub source: String,
}

/// Arquivos para colar ou soltar em outro programa sem gravá-los antes: o app diz os nomes e os
/// tamanhos, e o conteúdo só é lido quando a pessoa cola ou solta. Serve para o que está noutra
/// máquina, num zip ou num banco, e para dar outro nome ou outra pasta a arquivos do disco.
///
/// O `copy()` põe os arquivos na área de transferência, e o `begin_drag(controle)`, chamado no
/// `on_drag_start` ou no `on_pointer_move` do controle, os arrasta para fora da janela (o
/// `on_drag_end` do controle diz se alguém aceitou). A lista `files` é a dos arquivos do disco; o
/// conteúdo que o app produz entra pelo Rust, com o [`set_source`](Self::set_source) e um
/// [`VirtualFileSource`], que o sistema chama em threads dele. O app precisa continuar aberto até a
/// pessoa colar.
///
/// | Plataforma | Colar | Arrastar |
/// |---|---|---|
/// | Windows | sim, com o progresso do Explorer | sim |
/// | Linux | sim, por uma pasta virtual do FUSE (o `fusermount3`, que vem nas distribuições de uso comum) | não |
/// | macOS | sim | sim |
/// | Celular e navegador | não | não |
///
/// Onde não dá (`can_copy()` e `can_drag()` dizem), o método devolve o erro e o `on_error` avisa: grave os
/// arquivos no disco e use o `Clipboard` ou o `begin_drag_files`.
#[derive(Default)]
pub struct VirtualFiles {
    /// Os arquivos do disco a oferecer, em JSON: `[{"path": "relatório.pdf", "source":
    /// "C:/tmp/r1.pdf"}]`. Sem `path`, o nome do próprio arquivo.
    pub files: String,
    source: Option<Arc<dyn VirtualFileSource>>,
}

impl VirtualFiles {
    /// A origem do app, no lugar da lista `files` (`None`: volta para a lista).
    pub fn set_source(&mut self, source: Option<Arc<dyn VirtualFileSource>>) {
        self.source = source;
    }

    fn current(&self) -> Result<Arc<dyn VirtualFileSource>, String> {
        if let Some(source) = &self.source {
            return Ok(source.clone());
        }
        let mut disk = DiskFiles::new();
        for item in crate::records::parse_list::<VirtualFileItem>(&self.files) {
            let path = if item.path.trim().is_empty() {
                std::path::Path::new(&item.source).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            } else {
                item.path
            };
            disk.push(path, &item.source).map_err(|e| format!("{}: {e}", item.source))?;
        }
        Ok(Arc::new(disk))
    }

    /// Põe os arquivos na área de transferência.
    pub fn copy(&mut self, ctx: &mut EventCtx<'_>) -> Result<(), String> {
        let result = self.current().and_then(|source| ctx.ui.copy_virtual_files(source));
        self.told(ctx, result)
    }

    /// Prepara o arrasto a partir de `control`: começa quando o mouse sair da janela com o botão
    /// apertado.
    pub fn begin_drag(&mut self, ctx: &mut EventCtx<'_>, control: ComponentId) -> Result<(), String> {
        let result = self.current().and_then(|source| ctx.ui.begin_drag_virtual_files(control, source));
        self.told(ctx, result)
    }

    fn told(&self, ctx: &mut EventCtx<'_>, result: Result<(), String>) -> Result<(), String> {
        if let Err(message) = &result {
            ctx.fire("on_error", EventArgs::Text(message.clone()));
        }
        result
    }
}

impl Component for VirtualFiles {
    fn class_name(&self) -> &'static str {
        "VirtualFiles"
    }

    properties! {
        files: String as RecordList(&VIRTUAL_FILE_ITEM) => "Data";
        events: on_error: String
    }

    fn default_event(&self) -> Option<&'static str> {
        Some("on_error")
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("can_copy", &[], Some(PropKind::Bool)),
            MethodInfo::new("can_drag", &[], Some(PropKind::Bool)),
            MethodInfo::new("copy", &[], None),
            MethodInfo::new("begin_drag", &[PropKind::Component], None).params(&["control"]),
        ];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "can_copy" => return Ok(PropValue::Bool(ctx.ui.virtual_files_support().clipboard)),
            "can_drag" => return Ok(PropValue::Bool(ctx.ui.virtual_files_support().drag)),
            "copy" => self.copy(ctx)?,
            "begin_drag" => {
                let control = args.first().and_then(|a| a.to_component().ok()).flatten().ok_or("begin_drag: falta o controle")?;
                self.begin_drag(ctx, control)?;
            }
            _ => return Err(format!("VirtualFiles não tem o método '{method}'")),
        }
        Ok(PropValue::Null)
    }
}
