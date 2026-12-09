
/// O form frmOtpInputVerify: os componentes (resolvidos ao abrir; os que só existem em algumas
/// plataformas são `Option`) e o estado dele (`Data`, no arquivo do form). Cada janela
/// aberta tem a sua; os handlers são métodos dela.
pub struct FrmOtpInputVerify {
    pub form: Form,
    pub lblInstrucao: Label,
    pub otpCodigo: OtpInput,
    pub lblResultado: Label,
    pub data: super::otp_input_verify::Data,
}

/// Os componentes do frmOtpInputVerify sem o estado, para o código fora dos handlers
/// (`FrmOtpInputVerify::components(ui)`): uma cópia, que se usa à vontade com o `ui`.
#[derive(Clone, Copy, Debug)]
pub struct FrmOtpInputVerifyComponents {
    pub form: Form,
    pub lblInstrucao: Label,
    pub otpCodigo: OtpInput,
    pub lblResultado: Label,
}

impl std::ops::Deref for FrmOtpInputVerify {
    type Target = Form;
    fn deref(&self) -> &Form {
        &self.form
    }
}

impl FrmOtpInputVerify {
    /// Monta a instância de um frmOtpInputVerify recém-criado (o `register` liga). Um componente que
    /// sumiu do form ou mudou de classe impede o form de abrir, com a lista do que não bate.
    pub fn bind(ui: &mut Ui, root: ComponentId) -> Result<Box<dyn std::any::Any>, String> {
        #[allow(unused_mut)] // um form sem componentes não acrescenta nada
        let mut problems: Vec<String> = Vec::new();
        let instance = Self {
            form: Form { id: root },
            lblInstrucao: Label { id: handles::resolve(ui, root, "lblInstrucao", "Label", &mut problems) },
            otpCodigo: OtpInput { id: handles::resolve(ui, root, "otpCodigo", "OtpInput", &mut problems) },
            lblResultado: Label { id: handles::resolve(ui, root, "lblResultado", "Label", &mut problems) },
            data: Default::default(),
        };
        if !problems.is_empty() {
            return Err(format!("o form frmOtpInputVerify não bate com o código: {}", problems.join("; ")));
        }
        ui.set_form_components(root, Box::new(FrmOtpInputVerifyComponents {
            form: instance.form,
            lblInstrucao: instance.lblInstrucao,
            otpCodigo: instance.otpCodigo,
            lblResultado: instance.lblResultado,
        }));
        Ok(Box::new(instance))
    }

    /// Os componentes do frmOtpInputVerify aberto (o primeiro, se houver dois), sem o estado: valem
    /// também enquanto um handler dele roda, quando o `get` dá `None`. É o caminho no
    /// código que um handler do próprio frmOtpInputVerify chama (no handler mesmo, o `self`).
    pub fn components(ui: &Ui) -> Option<FrmOtpInputVerifyComponents> {
        ui.form_components(ui.find_path("frmOtpInputVerify")?)
    }

    /// Cria o frmOtpInputVerify (ou devolve o que já está criado); mostrar é com
    /// `ui.show`.
    pub fn create(ui: &mut Ui) -> Result<ComponentId, aylis::prelude::Error> {
        ui.create_form("frmOtpInputVerify")
    }

    /// Cria mais um frmOtpInputVerify dentro de `parent` (uma linha, um cartão: cada um com a sua
    /// instância e os handlers falando com ela) e devolve os componentes dele. O nome
    /// segue livre no form de `parent` (`frmOtpInputVerify`, `frmOtpInputVerify2`...).
    pub fn create_in(ui: &mut Ui, parent: ComponentId) -> Result<FrmOtpInputVerifyComponents, aylis::prelude::Error> {
        let root = ui.create_form_instance("frmOtpInputVerify")?;
        let name = ui.free_name_in(parent, "frmOtpInputVerify");
        if let Err(e) = ui.set_name(root, &name).and_then(|_| ui.set_parent(root, Some(parent))) {
            ui.free(root);
            return Err(e);
        }
        // Como o componente Frame: sem `fill` próprio, transparente (G05).
        if matches!(ui.get_prop(root, "fill"), Ok(aylis::prelude::PropValue::Null)) {
            let _ = ui.set_prop(root, "fill", aylis::prelude::Color::TRANSPARENT);
        }
        ui.form_components(root).ok_or(aylis::prelude::Error::InvalidId)
    }

    /// Os componentes de uma instância do frmOtpInputVerify (a raiz dela: o `form.id` de um
    /// [`create_in`](Self::create_in)).
    pub fn components_of(ui: &Ui, root: ComponentId) -> Option<FrmOtpInputVerifyComponents> {
        ui.form_components(root)
    }

    /// O frmOtpInputVerify aberto (o primeiro, se houver dois), para outro form ler ou mexer nele.
    ///
    /// Dentro de um handler do próprio frmOtpInputVerify, dá `None`: a instância está emprestada ao
    /// handler que roda. Ali, use o `self` do handler ou, no código chamado por ele,
    /// [`components`](Self::components) (em debug, o `None` por empréstimo avisa no stderr).
    pub fn get(ui: &Ui) -> Option<&FrmOtpInputVerify> {
        ui.form_instance(ui.find_path("frmOtpInputVerify")?)
    }

    pub fn get_mut(ui: &mut Ui) -> Option<&mut FrmOtpInputVerify> {
        let form = ui.find_path("frmOtpInputVerify")?;
        ui.form_instance_mut(form)
    }

    /// O Label deste form com o nome (`None` se não há um Label com ele).
    pub fn find_label(&self, name: &str) -> Option<Label> {
        match name {
            "lblInstrucao" => Some(self.lblInstrucao),
            "lblResultado" => Some(self.lblResultado),
            _ => None,
        }
    }

    /// O Label que disparou o evento (`None` se o `sender` não é um Label deste form).
    pub fn sender_as_label(&self, ui: &Ui, sender: ComponentId) -> Option<Label> {
        self.find_label(ui.name(sender)?)
    }

    /// O OtpInput deste form com o nome (`None` se não há um OtpInput com ele).
    pub fn find_otp_input(&self, name: &str) -> Option<OtpInput> {
        match name {
            "otpCodigo" => Some(self.otpCodigo),
            _ => None,
        }
    }

    /// O OtpInput que disparou o evento (`None` se o `sender` não é um OtpInput deste form).
    pub fn sender_as_otp_input(&self, ui: &Ui, sender: ComponentId) -> Option<OtpInput> {
        self.find_otp_input(ui.name(sender)?)
    }
}
