//! Provedor OpenAI — `POST /v1/chat/completions`.
//!
//! Formato bem diferente do Anthropic: tool calls vêm em `message.tool_calls`
//! (com `arguments` como **string JSON**), e cada resultado volta como uma
//! mensagem separada `role: "tool"` referenciando o `tool_call_id`.

use serde::{Deserialize, Serialize};

use super::{cliente_http, enviar_json};
use crate::erro::Erro;
use crate::tipos::{ChamadaFerramenta, DefinicaoFerramenta, Mensagem, Passo, ProvedorLLM};

const URL: &str = "https://api.openai.com/v1/chat/completions";
const MODELO_PADRAO: &str = "gpt-4o";
const MAX_TOKENS: u32 = 16_000;

pub struct OpenAI {
    http: reqwest::Client,
    api_key: String,
    modelo: String,
}

impl OpenAI {
    pub fn nova(api_key: String, modelo: Option<String>) -> Result<Self, Erro> {
        Ok(Self {
            http: cliente_http()?,
            api_key,
            modelo: modelo.unwrap_or_else(|| MODELO_PADRAO.to_string()),
        })
    }

    pub fn modelo(&self) -> &str {
        &self.modelo
    }
}

// ----- Wire format -----

#[derive(Serialize)]
struct Requisicao<'a> {
    model: &'a str,
    max_completion_tokens: u32,
    messages: Vec<Msg>,
    tools: Vec<Tool>,
}

#[derive(Serialize)]
struct Tool {
    #[serde(rename = "type")]
    tipo: &'static str,
    function: FuncaoDef,
}

#[derive(Serialize)]
struct FuncaoDef {
    name: String,
    description: String,
    parameters: serde_json::Value,
}

#[derive(Serialize)]
struct Msg {
    role: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<ToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct ToolCall {
    id: String,
    #[serde(rename = "type")]
    tipo: String,
    function: FuncaoCall,
}

#[derive(Serialize, Deserialize)]
struct FuncaoCall {
    name: String,
    /// Argumentos como string JSON — precisa de parse na volta.
    arguments: String,
}

#[derive(Deserialize)]
struct Resposta {
    choices: Vec<Escolha>,
}

#[derive(Deserialize)]
struct Escolha {
    message: MsgResp,
}

#[derive(Deserialize)]
struct MsgResp {
    content: Option<String>,
    tool_calls: Option<Vec<ToolCall>>,
}

impl ProvedorLLM for OpenAI {
    async fn turno(
        &self,
        sistema: &str,
        historico: &mut Vec<Mensagem>,
        ferramentas: &[DefinicaoFerramenta],
    ) -> Result<Passo, Erro> {
        let req = Requisicao {
            model: &self.modelo,
            max_completion_tokens: MAX_TOKENS,
            messages: montar_mensagens(sistema, historico),
            tools: ferramentas
                .iter()
                .map(|f| Tool {
                    tipo: "function",
                    function: FuncaoDef {
                        name: f.nome.clone(),
                        description: f.descricao.clone(),
                        parameters: f.schema.clone(),
                    },
                })
                .collect(),
        };

        let rb = self.http.post(URL).bearer_auth(&self.api_key);
        let resp: Resposta = enviar_json(rb, &req).await?;

        let escolha = resp
            .choices
            .into_iter()
            .next()
            .ok_or_else(|| Erro::Api {
                status: 200,
                kind: "resposta_vazia".to_string(),
                message: "OpenAI não retornou nenhuma choice".to_string(),
            })?;

        let texto = escolha.message.content.unwrap_or_default();
        let mut chamadas = Vec::new();
        if let Some(tcs) = escolha.message.tool_calls {
            for tc in tcs {
                // `arguments` é string JSON (pode vir vazia).
                let argumentos = if tc.function.arguments.trim().is_empty() {
                    serde_json::json!({})
                } else {
                    serde_json::from_str(&tc.function.arguments)?
                };
                chamadas.push(ChamadaFerramenta {
                    id: tc.id,
                    nome: tc.function.name,
                    argumentos,
                });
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
        "openai"
    }
}

/// Traduz o histórico neutro para mensagens do Chat Completions. O system entra
/// como a primeira mensagem; cada `ResultadosFerramenta` vira N mensagens `tool`.
fn montar_mensagens(sistema: &str, historico: &[Mensagem]) -> Vec<Msg> {
    let mut msgs = vec![Msg {
        role: "system",
        content: Some(sistema.to_string()),
        tool_calls: None,
        tool_call_id: None,
    }];

    for m in historico {
        match m {
            Mensagem::Usuario { texto } => msgs.push(Msg {
                role: "user",
                content: Some(texto.clone()),
                tool_calls: None,
                tool_call_id: None,
            }),
            Mensagem::Assistente { texto, chamadas } => {
                let tool_calls = (!chamadas.is_empty()).then(|| {
                    chamadas
                        .iter()
                        .map(|c| ToolCall {
                            id: c.id.clone(),
                            tipo: "function".to_string(),
                            function: FuncaoCall {
                                name: c.nome.clone(),
                                arguments: c.argumentos.to_string(),
                            },
                        })
                        .collect()
                });
                msgs.push(Msg {
                    role: "assistant",
                    content: texto.clone(),
                    tool_calls,
                    tool_call_id: None,
                });
            }
            Mensagem::ResultadosFerramenta { resultados } => {
                for r in resultados {
                    msgs.push(Msg {
                        role: "tool",
                        content: Some(r.conteudo.clone()),
                        tool_calls: None,
                        tool_call_id: Some(r.id.clone()),
                    });
                }
            }
        }
    }
    msgs
}
