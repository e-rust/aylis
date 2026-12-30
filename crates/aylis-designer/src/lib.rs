//! O designer do Aylis sem a IDE: o form aberto para edição ([`document`]), os forms de um projeto
//! ([`project`]) e as ferramentas do MCP que mexem neles ([`agent`]). A IDE desenha e edita por aqui, e
//! o `aylis-tool mcp` usa o mesmo sem janela.

pub mod agent;
pub mod code;
pub mod document;
pub mod project;
pub mod project_tools;
pub mod recordings;
pub mod rename;
pub mod search;
pub mod usages;
