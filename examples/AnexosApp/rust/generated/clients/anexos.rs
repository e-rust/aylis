//! Anexos: o cliente da API, com uma função por rota. Gerado pela IDE do Aylis a cada "Gerar
//! código", de `apis/anexos.json`: não edite.
#![allow(dead_code)]

use aylis::api_client;
use aylis::prelude::{ComponentId, Ui};

/// Onde a API atende, segundo a documentação dela.
pub const ORIGIN: &str = "http://127.0.0.1:8080";

/// Anexos. Os pedidos vão pelo `HttpClient` do form, com o `base_url` e os limites dele.
#[derive(Clone, Copy, Debug)]
pub struct Anexos {
    http: ComponentId,
}

impl Anexos {
    /// `http`: o `HttpClient` do form (`self.httpApi.id`).
    pub fn new(http: ComponentId) -> Self {
        Self { http }
    }

    /// Manda o token em todos os pedidos deste `HttpClient`.
    pub fn sign_in(self, ui: &mut Ui, token: &str) {
        api_client::set_header(ui, self.http, "Authorization", Some(format!("Bearer {token}")));
    }

    /// Esquece a credencial.
    pub fn sign_out(self, ui: &mut Ui) {
        api_client::set_header(ui, self.http, "Authorization", None);
    }

    /// Status
    pub fn status(self) -> status::Routes {
        status::Routes { http: self.http }
    }

    /// Conta
    pub fn conta(self) -> conta::Routes {
        conta::Routes { http: self.http }
    }

    /// Usuários
    pub fn usuarios(self) -> usuarios::Routes {
        usuarios::Routes { http: self.http }
    }

    /// Anexos
    pub fn anexos(self) -> anexos::Routes {
        anexos::Routes { http: self.http }
    }
}

/// Status
pub mod status {
    #![allow(unused_imports)]

    use aylis::api_client::serde::{Deserialize, Serialize};
    use aylis::api_client::serde_json::Value;
    use aylis::api_client::{self, ApiCall, ApiCallBuilder, ApiFault};
    use aylis::prelude::{ComponentId, HttpResponse, Ui};

    #[derive(Clone, Copy, Debug)]
    pub struct Routes {
        pub(super) http: ComponentId,
    }

    impl Routes {
        /// Diz se a API está no ar
        ///
        /// `GET /api/status`
        pub fn consultar(self, ui: &Ui) -> ApiCall<ConsultarReply> {
            ApiCallBuilder::new("GET", "/api/status")
                .reply(ui, self.http)
        }
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(crate = "aylis::api_client::serde", default)]
    pub struct ConsultarReply {
        #[serde(deserialize_with = "api_client::or_default")]
        pub name: String,
        #[serde(deserialize_with = "api_client::or_default")]
        pub version: String,
    }
}

/// Conta
pub mod conta {
    #![allow(unused_imports)]

    use aylis::api_client::serde::{Deserialize, Serialize};
    use aylis::api_client::serde_json::Value;
    use aylis::api_client::{self, ApiCall, ApiCallBuilder, ApiFault};
    use aylis::prelude::{ComponentId, HttpResponse, Ui};

    #[derive(Clone, Copy, Debug)]
    pub struct Routes {
        pub(super) http: ComponentId,
    }

    impl Routes {
        /// Devolve o token de acesso
        ///
        /// `POST /api/conta/entrar`
        pub fn entrar(self, ui: &Ui, request: EntrarRequest) -> ApiCall<EntrarReply> {
            ApiCallBuilder::new("POST", "/api/conta/entrar")
                .field("user", &request.user)
                .field("password", &request.password)
                .reply(ui, self.http)
        }

        /// De quem é o token e o que ele pode
        ///
        /// `GET /api/conta`
        pub fn consultar(self, ui: &Ui) -> ApiCall<ConsultarReply> {
            ApiCallBuilder::new("GET", "/api/conta")
                .reply(ui, self.http)
        }

        /// Troca a senha de quem chama
        ///
        /// `PUT /api/conta/senha`
        pub fn trocar_senha(self, ui: &Ui, request: TrocarSenhaRequest) -> ApiCall<()> {
            ApiCallBuilder::new("PUT", "/api/conta/senha")
                .field("current", &request.current)
                .field("password", &request.password)
                .done(ui, self.http)
        }
    }

    /// O pedido de `POST /api/conta/entrar`.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct EntrarRequest {
        pub user: String,
        pub password: String,
    }

    /// O pedido de `PUT /api/conta/senha`.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct TrocarSenhaRequest {
        /// A senha de agora
        pub current: String,
        /// A senha nova
        pub password: String,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(crate = "aylis::api_client::serde", default)]
    pub struct EntrarReply {
        #[serde(deserialize_with = "api_client::or_default")]
        pub token: String,
        #[serde(deserialize_with = "api_client::or_default")]
        pub permissions: Vec<String>,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(crate = "aylis::api_client::serde", default)]
    pub struct ConsultarReply {
        #[serde(deserialize_with = "api_client::or_default")]
        pub user: String,
        #[serde(deserialize_with = "api_client::or_default")]
        pub permissions: Vec<String>,
    }
}

/// Usuários
pub mod usuarios {
    #![allow(unused_imports)]

    use aylis::api_client::serde::{Deserialize, Serialize};
    use aylis::api_client::serde_json::Value;
    use aylis::api_client::{self, ApiCall, ApiCallBuilder, ApiFault};
    use aylis::prelude::{ComponentId, HttpResponse, Ui};

    #[derive(Clone, Copy, Debug)]
    pub struct Routes {
        pub(super) http: ComponentId,
    }

    impl Routes {
        /// Os usuários e as permissões deles
        ///
        /// `GET /api/usuarios`
        pub fn listar(self, ui: &Ui) -> ApiCall<Vec<ListarReply>> {
            ApiCallBuilder::new("GET", "/api/usuarios")
                .reply(ui, self.http)
        }

        /// Cria um usuário
        ///
        /// `POST /api/usuarios`
        pub fn criar(self, ui: &Ui, request: CriarRequest) -> ApiCall<CriarReply> {
            ApiCallBuilder::new("POST", "/api/usuarios")
                .field("user", &request.user)
                .field("password", &request.password)
                .field("permissions", &request.permissions)
                .reply(ui, self.http)
        }
    }

    /// O pedido de `POST /api/usuarios`.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct CriarRequest {
        pub user: String,
        pub password: String,
        /// De anexos.ler, anexos.enviar, anexos.administrar, usuarios.gravar
        pub permissions: Option<Vec<Value>>,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(crate = "aylis::api_client::serde", default)]
    pub struct ListarReply {
        #[serde(deserialize_with = "api_client::or_default")]
        pub user: String,
        #[serde(deserialize_with = "api_client::or_default")]
        pub permissions: Vec<String>,
    }

    pub type CriarReply = ListarReply;
}

/// Anexos
pub mod anexos {
    #![allow(unused_imports)]

    use aylis::api_client::serde::{Deserialize, Serialize};
    use aylis::api_client::serde_json::Value;
    use aylis::api_client::{self, ApiCall, ApiCallBuilder, ApiFault};
    use aylis::prelude::{ComponentId, HttpResponse, Ui};

    #[derive(Clone, Copy, Debug)]
    pub struct Routes {
        pub(super) http: ComponentId,
    }

    impl Routes {
        /// Os anexos, do mais novo ao mais antigo
        ///
        /// `GET /api/anexos`
        pub fn listar(self, ui: &Ui, request: ListarRequest) -> ApiCall<ListarReply> {
            ApiCallBuilder::new("GET", "/api/anexos")
                .query("search", request.search.as_ref())
                .query("before", request.before.as_ref())
                .query("limit", request.limit.as_ref())
                .reply(ui, self.http)
        }

        /// Guarda um arquivo (o corpo do pedido)
        ///
        /// `POST /api/anexos`
        pub fn enviar(self, ui: &Ui, request: EnviarRequest, body: Vec<u8>) -> ApiCall<EnviarReply> {
            ApiCallBuilder::new("POST", "/api/anexos")
                .query("name", Some(&request.name))
                .bytes("application/octet-stream", body)
                .reply(ui, self.http)
        }

        /// Os dados de um anexo
        ///
        /// `GET /api/anexos/{id}`
        pub fn consultar(self, ui: &Ui, request: ConsultarRequest) -> ApiCall<ConsultarReply> {
            ApiCallBuilder::new("GET", "/api/anexos/{id}")
                .path("id", &request.id)
                .reply(ui, self.http)
        }

        /// Apaga um anexo seu (ou qualquer um, com anexos.administrar)
        ///
        /// `DELETE /api/anexos/{id}`
        pub fn excluir(self, ui: &Ui, request: ExcluirRequest) -> ApiCall<()> {
            ApiCallBuilder::new("DELETE", "/api/anexos/{id}")
                .path("id", &request.id)
                .done(ui, self.http)
        }

        /// O arquivo; continua um download interrompido
        ///
        /// `GET /api/anexos/{id}/conteudo`
        pub fn baixar(self, ui: &Ui, request: BaixarRequest) -> ApiCall<HttpResponse> {
            ApiCallBuilder::new("GET", "/api/anexos/{id}/conteudo")
                .path("id", &request.id)
                .raw(ui, self.http)
        }

        /// O arquivo; continua um download interrompido
        ///
        /// `GET /api/anexos/{id}/conteudo`
        ///
        /// Grava a resposta em `file`, aos poucos, sem guardá-la na memória.
        pub fn baixar_to(self, ui: &Ui, request: BaixarRequest, file: impl Into<std::path::PathBuf>) -> ApiCall<std::path::PathBuf> {
            ApiCallBuilder::new("GET", "/api/anexos/{id}/conteudo")
                .path("id", &request.id)
                .save(ui, self.http, file.into())
        }

        /// Avisa, na hora, os anexos enviados e apagados
        ///
        /// `SSE /api/anexos/avisos`
        ///
        /// Liga o `EventStreamClient` `events` (`self.evtAvisos.id`) nesta rota: os eventos chegam no
        /// `on_event` dele, e ele volta sozinho se a conexão cair.
        pub fn acompanhar(self, ui: &mut Ui, events: ComponentId) -> Result<(), ApiFault> {
            ApiCallBuilder::new("GET", "/api/anexos/avisos")
                .listen(ui, self.http, events)
        }

        /// A conversa sobre um anexo, ao vivo
        ///
        /// `WS /api/anexos/{id}/conversa`
        ///
        /// Liga o `WebSocketClient` `socket` (`self.wsConversa.id`) nesta rota: as mensagens chegam no
        /// `on_message` dele.
        pub fn conversar(self, ui: &mut Ui, socket: ComponentId, request: ConversarRequest) -> Result<(), ApiFault> {
            ApiCallBuilder::new("GET", "/api/anexos/{id}/conversa")
                .path("id", &request.id)
                .connect(ui, self.http, socket, None)
        }
    }

    /// O pedido de `GET /api/anexos`.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct ListarRequest {
        /// Um pedaço do nome
        pub search: Option<String>,
        /// O `next` da página anterior
        pub before: Option<String>,
        /// Padrão: 50.
        pub limit: Option<i64>,
    }

    /// O pedido de `POST /api/anexos`.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct EnviarRequest {
        /// O nome do arquivo
        pub name: String,
    }

    /// O pedido de `GET /api/anexos/{id}`.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct ConsultarRequest {
        /// O código que o envio devolveu
        pub id: String,
    }

    /// O pedido de `DELETE /api/anexos/{id}`.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct ExcluirRequest {
        /// O código que o envio devolveu
        pub id: String,
    }

    /// O pedido de `GET /api/anexos/{id}/conteudo`.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct BaixarRequest {
        /// O código que o envio devolveu
        pub id: String,
    }

    /// O pedido de `WS /api/anexos/{id}/conversa`.
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct ConversarRequest {
        /// O código que o envio devolveu
        pub id: String,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(crate = "aylis::api_client::serde", default)]
    pub struct ListarReplyItems {
        #[serde(deserialize_with = "api_client::or_default")]
        pub id: String,
        #[serde(deserialize_with = "api_client::or_default")]
        pub name: String,
        #[serde(deserialize_with = "api_client::or_default")]
        pub size: i64,
        #[serde(deserialize_with = "api_client::or_default")]
        pub sha256: String,
        #[serde(deserialize_with = "api_client::or_default")]
        pub owner: String,
        #[serde(deserialize_with = "api_client::or_default")]
        pub sent_at: i64,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(crate = "aylis::api_client::serde", default)]
    pub struct ListarReply {
        #[serde(deserialize_with = "api_client::or_default")]
        pub items: Vec<ListarReplyItems>,
        #[serde(deserialize_with = "api_client::or_default")]
        pub next: String,
    }

    pub type EnviarReply = ListarReplyItems;

    pub type ConsultarReply = ListarReplyItems;
}
