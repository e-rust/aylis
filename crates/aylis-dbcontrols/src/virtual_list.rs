//! [`DataRepeater`]: a [`VirtualList`] ligada a um dataset: um item
//! por registro, desenhado com o modelo, com os campos de `item_bindings` preenchidos sozinhos.

use std::any::Any;

use aylis_controls::{RowSource, SelectionMode, VirtualList};
use aylis_core::{ChildPointer, Component, ComponentId, EventCtx, Key, KeyEvent, PointerEvent, Ui, properties};
use aylis_data::{DataEvent, FieldLink, data_set, view};

use crate::data_message;

/// Os registros do dataset por trás de um `DataSource`.
struct DataRows(ComponentId);

impl DataRows {
    fn data_set(&self, ui: &Ui) -> Option<ComponentId> {
        FieldLink { data_source: Some(self.0), data_field: String::new() }.data_set(ui)
    }
}

impl RowSource for DataRows {
    fn count(&self, ui: &Ui) -> usize {
        self.data_set(ui).map_or(0, |ds| view(ui, ds).record_count())
    }

    fn value(&self, ui: &Ui, row: usize, field: &str) -> Option<String> {
        let ds = self.data_set(ui)?;
        view(ui, ds).value_at(row, field).ok().map(|v| v.to_string())
    }

    /// O texto como o campo exibe (`display_format`, o lógico traduzido, a data no idioma),
    /// como nos controles ligados.
    fn text(&self, ui: &Ui, row: usize, field: &str) -> Option<String> {
        let ds = self.data_set(ui)?;
        view(ui, ds).text_at(row, field).ok()
    }
}

/// Lista virtual de registros: `data_source` dá a quantidade e os valores; `item_bindings`
/// (`"lblNome=nome;lblPreco=preco"`) liga os componentes do modelo aos campos. Com o foco,
/// as setas, Home e End andam pelos registros.
pub struct DataRepeater {
    pub base: VirtualList,
    /// O `DataSource` dos registros: um item por registro, com os campos de `item_bindings`.
    pub data_source: Option<ComponentId>,
    /// O clique num item (e o teclado) faz dele o registro atual, e a lista acompanha o
    /// cursor do dataset. Desligado, o item clicado só chega no `on_item_click`.
    pub move_cursor: bool,
}

impl Default for DataRepeater {
    fn default() -> Self {
        let mut base = VirtualList::default();
        base.base.set_can_focus(true).set_tab_stop(true);
        Self { base, data_source: None, move_cursor: true }
    }
}

impl DataRepeater {
    fn data_set(&self, ui: &Ui) -> Option<ComponentId> {
        DataRows(self.data_source?).data_set(ui)
    }

    /// Faz do item `index` o registro atual (com `move_cursor`).
    fn move_to(&mut self, ctx: &mut EventCtx<'_>, index: usize) {
        if !self.move_cursor {
            return;
        }
        let Some(ds) = self.data_set(ctx.ui) else { return };
        if view(ctx.ui, ds).rec_no() == Some(index) {
            return;
        }
        if let Err(e) = data_set(ctx.ui, ds).move_to(index) {
            ctx.fire("on_error", aylis_core::EventArgs::Text(e.message));
            return;
        }
        // O aviso do dataset não chega a este componente enquanto ele trata o evento: rola já.
        self.base.ensure_visible(ctx, index);
        ctx.repaint();
    }
}

impl Component for DataRepeater {
    fn class_name(&self) -> &'static str {
        "DataRepeater"
    }

    fn inner(&self) -> Option<&dyn Component> {
        Some(&self.base)
    }

    fn inner_mut(&mut self) -> Option<&mut dyn Component> {
        Some(&mut self.base)
    }

    fn control(&self) -> Option<&aylis_core::ControlBase> {
        Some(&self.base.base)
    }

    fn control_mut(&mut self) -> Option<&mut aylis_core::ControlBase> {
        Some(&mut self.base.base)
    }

    properties! {
        data_source: Option<ComponentId> => "Data",
        move_cursor: bool => "Behavior";
        events: on_error: String
    }

    fn child_pointer_mut(&mut self) -> Option<&mut dyn ChildPointer> {
        Some(self)
    }

    fn key_down(&mut self, ctx: &mut EventCtx<'_>, event: &KeyEvent) {
        // Com seleção, o teclado é o da lista (e o item escolhido vira o registro atual).
        if self.base.selection != SelectionMode::None {
            self.base.key_down(ctx, event);
            if let Ok(index) = usize::try_from(self.base.item_index) {
                self.move_to(ctx, index);
            }
            return;
        }
        if !self.move_cursor {
            return;
        }
        let Some(ds) = self.data_set(ctx.ui) else { return };
        let v = view(ctx.ui, ds);
        let count = v.record_count();
        if count == 0 {
            return;
        }
        let current = v.rec_no().unwrap_or(0);
        let target = match event.key {
            Key::Up => current.saturating_sub(1),
            Key::Down => (current + 1).min(count - 1),
            Key::Home => 0,
            Key::End => count - 1,
            _ => return,
        };
        self.move_to(ctx, target);
        ctx.set_handled();
    }

    /// Os da lista (`index_of`, `part`): o `invoke` já passa para ela.
    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        self.base.methods()
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if name == "data_source" {
            self.base.set_row_source(self.data_source.map(|ds| Box::new(DataRows(ds)) as Box<dyn RowSource>));
            self.base.resync(ctx);
        } else {
            self.base.property_changed(ctx, name);
        }
    }

    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn Any) {
        if crate::source_changed(message, self.data_source) {
            self.base.resync(ctx);
            return;
        }
        match data_message(message) {
            // O cursor andou: os itens são os mesmos; a lista só acompanha.
            Some(m) if m.event == DataEvent::Scrolled => {
                if self.move_cursor {
                    if let Some(index) = view(ctx.ui, m.data_set).rec_no() {
                        self.base.ensure_visible(ctx, index);
                        ctx.repaint();
                    }
                }
            }
            // Registros novos, apagados, alterados, filtro: preenche de novo.
            Some(m) if m.event != DataEvent::UpdateData => self.base.resync(ctx),
            Some(_) => {}
            None => self.base.message(ctx, message),
        }
    }
}

impl ChildPointer for DataRepeater {
    fn child_pressed(&mut self, ctx: &mut EventCtx<'_>, child: ComponentId, event: &PointerEvent) {
        self.base.child_pressed(ctx, child, event);
        if self.move_cursor && self.base.base.can_focus() {
            ctx.ui.set_focus(ctx.id);
        }
    }

    /// O item clicado vira o registro atual (o `on_item_click` sai antes, como na lista).
    fn child_clicked(&mut self, ctx: &mut EventCtx<'_>, child: ComponentId) {
        self.base.child_clicked(ctx, child);
        if let Some(index) = self.base.row_index(ctx.ui, ctx.id, child) {
            self.move_to(ctx, index);
        }
    }
}
