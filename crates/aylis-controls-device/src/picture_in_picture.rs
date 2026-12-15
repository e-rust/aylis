//! A janela pequena por cima dos outros apps (Picture-in-Picture): uma chamada de vídeo ou um
//! vídeo que continua à vista quando o usuário sai do app.

use aylis_core::platform::{PictureInPictureChanged, PictureInPictureParams};
use aylis_core::prop::PropKind;
use aylis_core::{Component, EventArgs, EventCtx, MethodInfo, PropValue, properties};

/// Picture-in-Picture: o app numa janela pequena por cima dos outros, como a chamada de vídeo
/// que continua ao sair do app. `active` deixa o app ir para a janela pequena (ligue durante a
/// chamada e desligue ao encerrar); com `auto_enter`, ele vai sozinho quando o usuário sai do
/// app (o botão de início, o gesto); `enter()` vai na hora. A janela tem a proporção
/// `aspect_width`:`aspect_height` (um dos dois em 0: a da janela; o Android aceita de 1:2,39 a
/// 2,39:1, e o que passar disso fica no limite).
///
/// `on_change` avisa a entrada (`true`) e a saída (`false`): o form troca o layout (esconde os
/// botões, deixa só o vídeo), e o tamanho novo chega como sempre, pelo redimensionamento da
/// janela. Na janela pequena, o toque mostra os controles do sistema, não os do app.
///
/// Hoje, o Android 8+ (a entrada sozinha pelo sistema no 12+; antes, ao sair do app). A
/// publicação marca a activity com `supportsPictureInPicture` quando um form usa o componente.
/// Nas outras plataformas não liga: `supported` fica falso e `enter()` devolve o erro.
pub struct PictureInPicture {
    /// O app pode ir para a janela pequena (ligue durante a chamada ou o vídeo).
    pub active: bool,
    /// Vai sozinho para a janela pequena quando o usuário sai do app.
    pub auto_enter: bool,
    /// A largura da proporção da janela pequena (16 de 16:9); 0: a proporção da janela.
    pub aspect_width: u32,
    /// A altura da proporção da janela pequena (9 de 16:9); 0: a proporção da janela.
    pub aspect_height: u32,
    entered: bool,
    supported: bool,
    applied: Option<PictureInPictureParams>,
}

impl Default for PictureInPicture {
    fn default() -> Self {
        Self { active: true, auto_enter: false, aspect_width: 16, aspect_height: 9, entered: false, supported: false, applied: None }
    }
}

impl PictureInPicture {
    /// Está na janela pequena agora.
    pub fn entered(&self) -> bool {
        self.entered
    }

    /// O aparelho tem a janela pequena (sabido depois de o componente aplicar, no primeiro timer).
    pub fn supported(&self) -> bool {
        self.supported
    }

    fn set_b(&mut self, _: bool) {}

    fn params(&self) -> PictureInPictureParams {
        PictureInPictureParams { enabled: self.active, aspect_width: self.aspect_width, aspect_height: self.aspect_height, auto_enter: self.auto_enter }
    }

    /// Manda à plataforma o que mudou.
    fn apply(&mut self, ctx: &mut EventCtx<'_>) {
        let params = self.params();
        self.applied = Some(params);
        let id = ctx.id;
        if let Some(service) = ctx.ui.services_mut().picture_in_picture.as_mut() {
            self.supported = service.supported();
            service.configure(id, params);
        }
    }
}

impl Component for PictureInPicture {
    fn timed(&self) -> Option<&dyn aylis_core::Timed> {
        Some(self)
    }

    fn timed_mut(&mut self) -> Option<&mut dyn aylis_core::Timed> {
        Some(self)
    }

    fn class_name(&self) -> &'static str {
        "PictureInPicture"
    }

    properties! {
        active: bool => "Behavior",
        auto_enter: bool => "Behavior",
        aspect_width: u32 => "Behavior",
        aspect_height: u32 => "Behavior";
        events: on_change: bool;
        computed: entered: bool => entered / set_b, supported: bool => supported / set_b
    }

    fn methods(&self) -> &'static [MethodInfo] {
        const METHODS: &[MethodInfo] = &[MethodInfo::new("enter", &[], Some(PropKind::Bool))];
        METHODS
    }

    /// `enter()`: vai para a janela pequena agora (com `active` desligado, liga antes).
    fn invoke(&mut self, ctx: &mut EventCtx<'_>, method: &str, _args: &[PropValue]) -> Result<PropValue, String> {
        match method {
            "enter" => {
                self.active = true;
                if self.applied != Some(self.params()) {
                    self.apply(ctx);
                }
                match ctx.ui.services_mut().picture_in_picture.as_mut() {
                    Some(service) if service.supported() => service.enter().map(|()| PropValue::Bool(true)),
                    _ => Err(aylis_core::messages::t("este aparelho não tem a janela pequena (Picture-in-Picture)")),
                }
            }
            _ => Err(format!("PictureInPicture não tem o método '{method}'")),
        }
    }

    /// A plataforma avisou a entrada ou a saída da janela pequena.
    fn message(&mut self, ctx: &mut EventCtx<'_>, message: &dyn std::any::Any) {
        if let Some(changed) = message.downcast_ref::<PictureInPictureChanged>()
            && changed.active != self.entered
        {
            self.entered = changed.active;
            ctx.fire("on_change", EventArgs::Value(changed.active.into()));
        }
    }
}

impl aylis_core::Timed for PictureInPicture {
    /// Só até aplicar: mudar uma propriedade liga de novo.
    fn timer_interval(&self) -> Option<f64> {
        (self.applied != Some(self.params())).then_some(0.25)
    }

    fn timer(&mut self, ctx: &mut EventCtx<'_>) {
        if ctx.ui.design_mode() || self.applied == Some(self.params()) {
            return;
        }
        self.apply(ctx);
    }
}
