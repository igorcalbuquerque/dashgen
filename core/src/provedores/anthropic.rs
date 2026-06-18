//! Provedor Anthropic — `POST /v1/messages`.
//!
//! Content blocks polimórficos modelados com um enum serde tagged (`type`):
//! `text` / `tool_use` / `tool_result`. O loop continua enquanto a resposta
//! traz blocos `tool_use`.

use serde::{Deserialize, Serialize};

use super::{cliente_http, enviar_json};
use crate::erro::Erro;
use crate::tipos::{
    ChamadaFerramenta, DefinicaoFerramenta, Mensagem, Passo, ProvedorLLM,
};

const URL: &str = "https://api.anthropic.com/v1/messages";
const VERSAO: &str = "2023-06-01";
const OAUTH_BETA: &str = "oauth-2025-04-20";
const MODELO_PADRAO: &str = "claude-sonnet-4-6";
const MAX_TOKENS: u32 = 16_000;

/// Como autenticar na Anthropic.
enum Autenticacao {
    /// `x-api-key`, a partir de `ANTHROPIC_API_KEY`.
    ApiKey(String),
    /// Token OAuth obtido (e renovado) pela CLI `ant` — login via browser.
    AntOauth,
}

pub struct Anthropic {
    http: reqwest::Client,
    auth: Autenticacao,
    modelo: String,
}

impl Anthropic {
    fn com_auth(auth: Autenticacao, modelo: Option<String>) -> Result<Self, Erro> {
        Ok(Self {
            http: cliente_http()?,
            auth,
            modelo: modelo.unwrap_or_else(|| MODELO_PADRAO.to_string()),
        })
    }

    /// Autentica com `x-api-key`.
    pub fn com_api_key(api_key: String, modelo: Option<String>) -> Result<Self, Erro> {
        Self::com_auth(Autenticacao::ApiKey(api_key), modelo)
    }

    /// Autentica com o login de browser feito via `ant auth login`. Falha já aqui
    /// se não houver um login utilizável.
    pub fn com_browser(modelo: Option<String>) -> Result<Self, Erro> {
        if !ant_tem_login() {
            return Err(Erro::Configuracao(
                "nenhum login da Anthropic CLI encontrado. Rode `ant auth login` \
                 (requer a Anthropic CLI `ant`)."
                    .to_string(),
            ));
        }
        Self::com_auth(Autenticacao::AntOauth, modelo)
    }

    /// Resolve a autenticação a partir do ambiente: prefere `ANTHROPIC_API_KEY`;
    /// na ausência dela, usa o login de browser feito via `ant auth login`.
    pub fn da_env(modelo: Option<String>) -> Result<Self, Erro> {
        match std::env::var("ANTHROPIC_API_KEY") {
            Ok(k) if !k.trim().is_empty() => Self::com_api_key(k, modelo),
            _ if ant_tem_login() => Self::com_auth(Autenticacao::AntOauth, modelo),
            _ => Err(Erro::Configuracao(
                "Anthropic: defina ANTHROPIC_API_KEY, ou faça login no browser com \
                 `ant auth login` (requer a Anthropic CLI `ant`)."
                    .to_string(),
            )),
        }
    }

    pub fn modelo(&self) -> &str {
        &self.modelo
    }

    /// Rótulo do modo de autenticação, para o log de início.
    pub fn auth_label(&self) -> &'static str {
        match self.auth {
            Autenticacao::ApiKey(_) => "api-key",
            Autenticacao::AntOauth => "browser/ant",
        }
    }
}

// ----- Wire format -----

#[derive(Serialize)]
struct Requisicao<'a> {
    model: &'a str,
    max_tokens: u32,
    system: &'a str,
    messages: Vec<Msg>,
    tools: Vec<Tool>,
}

#[derive(Serialize)]
struct Tool {
    name: String,
    description: String,
    input_schema: serde_json::Value,
}

#[derive(Serialize)]
struct Msg {
    role: &'static str,
    content: Vec<Bloco>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Bloco {
    Text {
        text: String,
    },
    ToolUse {
        id: String,
        name: String,
        input: serde_json::Value,
    },
    ToolResult {
        tool_use_id: String,
        content: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        is_error: Option<bool>,
    },
}

#[derive(Deserialize)]
struct Resposta {
    content: Vec<Bloco>,
}

impl ProvedorLLM for Anthropic {
    async fn turno(
        &self,
        sistema: &str,
        historico: &mut Vec<Mensagem>,
        ferramentas: &[DefinicaoFerramenta],
    ) -> Result<Passo, Erro> {
        let req = Requisicao {
            model: &self.modelo,
            max_tokens: MAX_TOKENS,
            system: sistema,
            messages: montar_mensagens(historico),
            tools: ferramentas
                .iter()
                .map(|f| Tool {
                    name: f.nome.clone(),
                    description: f.descricao.clone(),
                    input_schema: f.schema.clone(),
                })
                .collect(),
        };

        // OAuth usa `Authorization: Bearer` + o header beta; o token é buscado
        // (e renovado) a cada turno, então não expira no meio do loop.
        let rb = match &self.auth {
            Autenticacao::ApiKey(k) => self
                .http
                .post(URL)
                .header("x-api-key", k)
                .header("anthropic-version", VERSAO),
            Autenticacao::AntOauth => self
                .http
                .post(URL)
                .bearer_auth(obter_token_ant()?)
                .header("anthropic-version", VERSAO)
                .header("anthropic-beta", OAUTH_BETA),
        };

        let resp: Resposta = enviar_json(rb, &req).await?;

        // Separa texto de tool_use e anexa o turno do assistant ao histórico.
        let mut texto = String::new();
        let mut chamadas = Vec::new();
        for bloco in resp.content {
            match bloco {
                Bloco::Text { text } => texto.push_str(&text),
                Bloco::ToolUse { id, name, input } => chamadas.push(ChamadaFerramenta {
                    id,
                    nome: name,
                    argumentos: input,
                }),
                Bloco::ToolResult { .. } => {}
            }
        }

        historico.push(Mensagem::Assistente {
            texto: (!texto.is_empty()).then(|| texto.clone()),
            chamadas: chamadas.clone(),
        });

        if chamadas.is_empty() {
            Ok(Passo::Final(texto))
        } else {
            Ok(Passo::Chamadas(chamadas))
        }
    }

    fn nome(&self) -> &'static str {
        "anthropic"
    }
}

// ----- Login via browser, delegado à Anthropic CLI (`ant`) -----

/// `true` se há um login de browser utilizável via `ant`.
pub(super) fn ant_tem_login() -> bool {
    token_ant().map(|t| !t.is_empty()).unwrap_or(false)
}

/// Obtém um access token fresco do `ant` (que o renova se necessário).
fn obter_token_ant() -> Result<String, Erro> {
    let token = token_ant()?;
    if token.is_empty() {
        return Err(Erro::Configuracao(
            "a Anthropic CLI não retornou um token. Rode `ant auth login`.".to_string(),
        ));
    }
    Ok(token)
}

/// Chama `ant auth print-credentials --access-token` e devolve o token.
/// (A flag `--access-token` imprime só o token; sem ela, sai o JSON inteiro.)
/// Status de falha (ex.: não logado) vira string vazia; `ant` ausente vira erro.
fn token_ant() -> Result<String, Erro> {
    let saida = std::process::Command::new("ant")
        .args(["auth", "print-credentials", "--access-token"])
        .output()
        .map_err(|e| {
            Erro::Configuracao(format!(
                "não consegui executar `ant` (instale a Anthropic CLI): {e}"
            ))
        })?;
    if !saida.status.success() {
        return Ok(String::new());
    }
    Ok(String::from_utf8_lossy(&saida.stdout).trim().to_string())
}

/// Traduz o histórico neutro para mensagens da Messages API.
fn montar_mensagens(historico: &[Mensagem]) -> Vec<Msg> {
    historico
        .iter()
        .map(|m| match m {
            Mensagem::Usuario { texto } => Msg {
                role: "user",
                content: vec![Bloco::Text { text: texto.clone() }],
            },
            Mensagem::Assistente { texto, chamadas } => {
                let mut content = Vec::new();
                if let Some(t) = texto {
                    content.push(Bloco::Text { text: t.clone() });
                }
                for c in chamadas {
                    content.push(Bloco::ToolUse {
                        id: c.id.clone(),
                        name: c.nome.clone(),
                        input: c.argumentos.clone(),
                    });
                }
                Msg {
                    role: "assistant",
                    content,
                }
            }
            Mensagem::ResultadosFerramenta { resultados } => Msg {
                role: "user",
                content: resultados
                    .iter()
                    .map(|r| Bloco::ToolResult {
                        tool_use_id: r.id.clone(),
                        content: r.conteudo.clone(),
                        is_error: r.erro.then_some(true),
                    })
                    .collect(),
            },
        })
        .collect()
}
