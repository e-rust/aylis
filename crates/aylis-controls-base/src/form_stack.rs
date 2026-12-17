//! [`FormStack`]: as telas de um app de celular com abas. Cada aba tem a pilha de forms dela, e a
//! barra de abas, que fica fora da pilha, continua à vista nas telas de detalhe.

use aylis_core::{
    Align, Canvas, Color, Component, ComponentId, ControlBase, EventArgs, EventCtx, PaintCtx, PropValue, Stroke, TextAlign, TextStyle, Ui, properties,
};

use crate::leaf_control;

/// Uma pilha de telas (forms) por aba. `tab_forms` são os forms das abas, na ordem; o de `tab_index`
/// aparece, criado na primeira vez em que a aba é escolhida. `push` põe uma tela por cima na aba
/// atual e `pop` volta; fechar a tela pelo `close` dela também volta. Cada aba guarda a pilha
/// dela, e a tecla Voltar do Android fecha a tela de cima antes de sair do app.
///
/// Ponha-o com `align: client` no form principal, com uma `BottomNavigation` embaixo ligada a ele
/// pelo `form_stack`. A entrada de cada tela é a `transition` do form. O `on_navigate` avisa
/// quando uma tela entra ou sai da pilha da aba, com quantas ficaram.
pub struct FormStack {
    pub base: ControlBase,
    /// Os forms das abas, separados por `;`.
    pub tab_forms: String,
    /// A aba à vista (a partir de 0).
    pub tab_index: i64,
}

impl Default for FormStack {
    fn default() -> Self {
        let mut base = ControlBase::new(320.0, 400.0);
        base.set_align(Align::Client).set_clip_children(true);
        Self { base, tab_forms: String::new(), tab_index: 0 }
    }
}

/// O form de cada aba.
fn names(forms: &str) -> Vec<&str> {
    forms.split(';').map(str::trim).filter(|n| !n.is_empty()).collect()
}

impl FormStack {
    /// Põe o form `form`, já criado, por cima na aba atual.
    pub fn push_form(ui: &mut Ui, stack: ComponentId, form: ComponentId) -> Result<(), String> {
        ui.invoke(stack, "push_form", &[PropValue::Component(Some(form))]).map(|_| ()).map_err(|e| e.to_string())
    }

    /// As telas da aba atual, de baixo para cima.
    pub fn screens(ui: &Ui, stack: ComponentId) -> Vec<ComponentId> {
        ui.hosted_forms(stack, ui.hosted_layer(stack))
    }

    fn tab_count(&self) -> usize {
        names(&self.tab_forms).len()
    }

    fn tab(&self) -> usize {
        self.tab_index.max(0) as usize
    }

    /// A primeira tela da aba (criada na primeira vez) e a aba à vista.
    fn open_tab(forms: &str, tab: usize, ui: &mut Ui, id: ComponentId) -> Result<(), String> {
        if ui.hosted_forms(id, tab).is_empty() {
            if let Some(name) = names(forms).get(tab) {
                let form = ui.create_form(name).map_err(|e| e.to_string())?;
                ui.host_form(form, id, tab).map_err(|e| e.to_string())?;
            }
        }
        ui.set_hosted_layer(id, tab);
        Ok(())
    }

    fn push(&self, ui: &mut Ui, id: ComponentId, form: ComponentId) -> Result<(), String> {
        let tab = self.tab();
        Self::open_tab(&self.tab_forms, tab, ui, id)?;
        ui.host_form(form, id, tab).map_err(|e| e.to_string())?;
        ui.fire(id, "on_navigate", &EventArgs::Value(PropValue::Int(ui.hosted_forms(id, tab).len() as i64)));
        Ok(())
    }
}

impl Component for FormStack {
    leaf_control!("FormStack");

    properties! {
        tab_forms: String as List => "Data",
        tab_index: i64 [index(tab_count)] => "Data";
        events: on_navigate: i64
    }

    fn methods(&self) -> &'static [aylis_core::MethodInfo] {
        use aylis_core::{MethodInfo, PropKind};
        const METHODS: &[MethodInfo] = &[
            MethodInfo::new("push", &[PropKind::FormName], Some(PropKind::Component)).params(&["form"]),
            MethodInfo::new("push_form", &[PropKind::Component], None).params(&["form"]),
            MethodInfo::new("pop", &[], Some(PropKind::Bool)),
            MethodInfo::new("pop_to_root", &[], None),
            MethodInfo::new("depth", &[], Some(PropKind::Int)),
            MethodInfo::new("top", &[], Some(PropKind::Component)),
        ];
        METHODS
    }

    /// `push(form)`: cria o form pelo nome e o põe por cima na aba atual (devolve ele);
    /// `push_form(form)`: um já criado; `pop()`: fecha a tela de cima (`false` se é a primeira da
    /// aba, ou se ela recusou no `on_close_query`); `pop_to_root()`: volta à primeira; `depth()`:
    /// quantas telas a aba tem; `top()`: a que está à vista.
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, args: &[PropValue]) -> Result<PropValue, String> {
        let id = ctx.id;
        let screens = ctx.ui.hosted_forms(id, self.tab());
        match method {
            "push" => {
                let name = args.first().and_then(|v| v.to_str().ok()).map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| aylis_core::messages::t("informe o form").to_string())?.to_string();
                let form = ctx.ui.create_form(&name).map_err(|e| e.to_string())?;
                self.push(ctx.ui, id, form)?;
                Ok(PropValue::Component(Some(form)))
            }
            "push_form" => {
                let Some(PropValue::Component(Some(form))) = args.first() else { return Err(aylis_core::messages::t("informe o form").into()) };
                self.push(ctx.ui, id, *form)?;
                Ok(PropValue::Null)
            }
            "pop" => Ok(PropValue::Bool(screens.len() > 1 && screens.last().is_some_and(|&top| ctx.ui.close(top)))),
            "pop_to_root" => {
                // As do meio, escondidas, primeiro: só a de cima sai à vista, direto para a primeira.
                for &form in screens.iter().skip(1).rev().skip(1).chain(screens.iter().skip(1).last()) {
                    if !ctx.ui.close(form) {
                        break;
                    }
                }
                Ok(PropValue::Null)
            }
            "depth" => Ok(PropValue::Int(screens.len() as i64)),
            "top" => Ok(PropValue::Component(screens.last().copied())),
            _ => Err(format!("FormStack não tem o método '{method}'")),
        }
    }

    fn property_changed(&mut self, ctx: &mut EventCtx<'_>, name: &str) {
        if !matches!(name, "tab_forms" | "tab_index") || ctx.ui.design_mode() {
            return;
        }
        // Fora do carregamento do form em que a pilha está: criar outro form no meio dele não dá.
        let id = ctx.id;
        ctx.ui.set_timeout(0, move |ui| {
            let Some((forms, tab)) = ui.get::<FormStack>(id).map(|s| (s.tab_forms.clone(), s.tab())) else { return };
            if let Err(message) = FormStack::open_tab(&forms, tab, ui, id) {
                let path = ui.path_of(id);
                ui.raise_exception(aylis_core::Exception { message, path, event: String::new() });
            }
        });
    }

    fn paint(&self, canvas: &mut dyn Canvas, ctx: &PaintCtx<'_>) {
        // No designer a pilha se mostra: em execução, quem aparece são as telas.
        if !ctx.design {
            return;
        }
        let color = Color { a: 140, ..ctx.style.text };
        canvas.stroke_rect(ctx.rect.inflate(-0.5), 0.0, &Stroke::new(color, 1.0).dashed(vec![4.0, 3.0]));
        let style = TextStyle { h_align: TextAlign::Center, v_align: TextAlign::Center, color, ..ctx.text_style() };
        let text = names(&self.tab_forms).get(self.tab()).map_or_else(|| "FormStack".to_string(), |n| format!("FormStack: {n}"));
        canvas.draw_text(&text, ctx.rect, &style);
    }
}
