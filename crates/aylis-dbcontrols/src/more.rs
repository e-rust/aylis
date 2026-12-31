//! A imagem de um campo (o `DBImage`).

use std::any::Any;

use aylis_controls::ImageView;
use aylis_core::messages::{t, tf};
use aylis_core::platform::FileDialogOptions;
use aylis_core::{Canvas, Component, ComponentId, EventArgs, EventCtx, Image, ImageSource, Key, KeyEvent, MethodInfo, PaintCtx, PointerEvent, PropValue, Stroke, Ui, properties};
use aylis_data::{DataEvent, FieldLink, FieldType, Value};

use crate::{data_message, link_of};

// ---------------------------------------------------------------------------

/// Imagem de um campo: campo `blob` com os bytes da imagem (PNG,
/// JPEG...) ou campo de texto com o caminho de um arquivo do projeto.
///
/// Com `editable`, a pessoa troca a imagem de um campo `blob`: Ctrl+V cola uma imagem ou um
/// arquivo copiado, soltar um arquivo em cima o carrega, dois cliques (ou Enter) abrem a escolha
/// do arquivo e Delete tira a imagem. O dataset entra em edição, como num campo de texto.
#[derive(Default)]
pub struct DBImage {
    pub base: ImageView,
    /// O `DataSource` do registro cuja imagem aparece.
    pub data_source: Option<ComponentId>,
    /// O campo com a imagem: `blob` com os bytes (PNG, JPEG...) ou texto com o caminho de um
    /// arquivo do projeto.
    pub data_field: String,
    /// Deixa a pessoa trocar a imagem de um campo `blob` (colar, soltar um arquivo, escolher ou
    /// tirar).
    pub editable: bool,
}

impl DBImage {
    pub fn new(data_source: ComponentId, data_field: &str) -> Self {
        Self { data_source: Some(data_source), data_field: data_field.to_string(), ..Default::default() }
    }

    fn link(&self) -> FieldLink {
        link_of(self.data_source, &self.data_field)
    }

    /// Dá para trocar a imagem agora: `editable`, um campo `blob` e um registro que se edita.
    pub fn can_edit(&self, ui: &Ui) -> bool {
        let link = self.link();
        self.editable && link.field(ui).is_some_and(|f| f.field_type == FieldType::Blob) && link.can_modify(ui)
    }

    /// Grava `bytes` no campo (vazio tira a imagem) e avisa, ou diz por que não.
    fn store(&mut self, ctx: &mut EventCtx<'_>, bytes: Vec<u8>) {
        let link = self.link();
        let value = if bytes.is_empty() { Value::Null } else { Value::Blob(bytes) };
        let result = link.begin_edit(ctx.ui).and_then(|()| link.write_value(ctx.ui, value));
        self.load(ctx.ui);
        match result {
            Ok(()) => ctx.fire("on_image_change", EventArgs::None),
            Err(e) => ctx.fire("on_error", EventArgs::Text(e.message)),
        }
        ctx.repaint();
    }

    /// Carrega o arquivo `path` no campo, se for uma imagem.
    fn store_file(&mut self, ctx: &mut EventCtx<'_>, path: &str) {
        match aylis_core::files::read(path) {
            Ok(bytes) if aylis_controls::png::image_size(&bytes).is_some() => self.store(ctx, bytes),
            Ok(_) => ctx.fire("on_error", EventArgs::Text(tf("{0} não é uma imagem que o app abre", &[&file_name(path)]))),
            Err(e) => ctx.fire("on_error", EventArgs::Text(format!("{}: {e}", file_name(path)))),
        }
    }

    /// Cola a imagem ou o arquivo copiado (o Ctrl+V). `false`: não há imagem para colar, ou o
    /// campo não se edita.
    pub fn paste_image(&mut self, ctx: &mut EventCtx<'_>) -> bool {
        if !self.can_edit(ctx.ui) {
            return false;
        }
        if let Some(path) = aylis_core::clipboard::files(ctx.ui).into_iter().next() {
            self.store_file(ctx, &path);
            return true;
        }
        let Some(image) = aylis_core::clipboard::image(ctx.ui) else { return false };
        // O arquivo copiado como está; os pixels (uma captura de tela), em PNG.
        let bytes = match image.source() {
            ImageSource::Encoded(bytes) => Some(bytes.clone()),
            _ => aylis_controls::png::to_png(&image),
        };
        let Some(bytes) = bytes else { return false };
        self.store(ctx, bytes);
        true
    }

    /// Tira a imagem do campo (o Delete).
    pub fn clear_image(&mut self, ctx: &mut EventCtx<'_>) {
        if self.can_edit(ctx.ui) && !self.link().value(ctx.ui).is_null() {
            self.store(ctx, Vec::new());
        }
    }

    /// Abre a escolha do arquivo do sistema; o escolhido vai para o campo.
    pub fn choose_image(&mut self, ctx: &mut EventCtx<'_>) {
        if !self.can_edit(ctx.ui) {
            return;
        }
        let id = ctx.id;
        let extensions = ["png", "jpg", "jpeg", "gif", "webp", "bmp"].map(String::from).to_vec();
        let options = FileDialogOptions { filters: vec![(t("Imagens"), extensions)], owner: Some(ctx.ui.root_of(id)), ..Default::default() };
        let poster = ctx.ui.poster();
        let done = Box::new(move |paths: Vec<String>| {
            let Some(path) = paths.into_iter().next() else { return };
            poster.post(move |ui| {
                ui.with_component(id, |c, ctx| {
                    let any: &mut dyn Any = c;
                    // O registro pode ter mudado de situação enquanto o diálogo estava aberto.
                    if let Some(image) = any.downcast_mut::<DBImage>().filter(|i| i.can_edit(ctx.ui)) {
                        image.store_file(ctx, &path);
                    }
                });
            });
        });
        if let Some(service) = ctx.ui.services_mut().file_dialogs.as_mut() {
            service.show(options, done);
        }
    }

    fn load(&mut self, ui: &Ui) {
        match self.link().value(ui) {
            Value::Blob(bytes) if !bytes.is_empty() => {
                self.base.set_picture(Some(Image::encoded(bytes)));
                self.base.image.clear();
            }
            Value::String(path) => {
                self.base.set_picture(None);
                self.base.image = path;
            }
            _ => {
                self.base.set_picture(None);
                self.base.image.clear();
            }
        }
    }
}

/// O nome do arquivo, sem a pasta (para a mensagem).
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

impl Component for DBImage {
    fn class_name(&self) -> &'static str {
        "DBImage"
    }

    fn inner(&self) -> Option<&dyn Component> {
        Some(&self.base)
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Component> {
        Some(&mut self.base)
    }

    properties! {
        data_source: Option<ComponentId> => "Data",
        data_field: String => "Data",
        editable: bool => "Behavior";
        events: on_image_change: (), on_error: String
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("choose_image", &[], None), MethodInfo::new("paste_image", &[], None), MethodInfo::new("clear_image", &[], None)];
        METHODS
    }

    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "choose_image" => self.choose_image(ctx),
            "paste_image" => {
                self.paste_image(ctx);
            }
            "clear_image" => self.clear_image(ctx),
            _ => return self.base.invoke(ctx, method, args),
        }
        Ok(PropValue::Null)
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "editable" {
            let on = self.editable;
            self.base.base.set_can_focus(on).set_tab_stop(on);
        }
        self.base.property_changed(ctx, name);
    }

    fn platform_hooks(&self) -> Option<&dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn platform_hooks_mut(&mut self) -> Option<&mut dyn aylis_core::PlatformHooks> {
        Some(self)
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        let ctrl = event.modifiers.ctrl;
        if self.can_edit(ctx.ui) {
            match event.key {
                Key::Char('v' | 'V') if ctrl => {
                    self.paste_image(ctx);
                }
                Key::Insert if event.modifiers.shift => {
                    self.paste_image(ctx);
                }
                Key::Delete if !ctrl => self.clear_image(ctx),
                Key::Enter | Key::Space if !ctrl => self.choose_image(ctx),
                _ => return self.base.key_down(ctx, event),
            }
            ctx.set_handled();
            return;
        }
        self.base.key_down(ctx, event);
    }

    fn pointer_down(&mut self, ctx: &mut EventCtx<'_>, event: &PointerEvent) {
        // Com o `drag_pan`, os dois cliques são da imagem ampliada.
        if event.click_count == 2 && !self.base.drag_pan && self.can_edit(ctx.ui) {
            self.choose_image(ctx);
            ctx.set_handled();
            return;
        }
        self.base.pointer_down(ctx, event);
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        self.base.paint(canvas, ctx);
        if self.editable && ctx.state.focused {
            canvas.stroke_rect(ctx.rect.inflate(-1.0), self.base.radius.max(3.0), &Stroke::new(ctx.theme.color("focus_ring"), 2.0));
        }
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn Any) {
        if crate::source_changed(message, self.data_source) {
            self.load(ctx.ui);
            ctx.repaint();
            return;
        }
        let Some(m) = data_message(message) else { return };
        if !self.link().concerns(ctx.ui, m) || m.event == DataEvent::UpdateData {
            return;
        }
        self.load(ctx.ui);
        ctx.repaint();
    }
}

impl aylis_core::PlatformHooks for DBImage {
    /// O arquivo solto em cima vai para o campo; sem poder editar, segue para o pai.
    fn files_dropped(&mut self, ctx: &mut EventCtx<'_>, paths: &[String]) -> bool {
        let Some(path) = paths.first().filter(|_| ctx.ui.is_effectively_enabled(ctx.id) && self.can_edit(ctx.ui)) else { return false };
        self.store_file(ctx, path);
        true
    }
}
