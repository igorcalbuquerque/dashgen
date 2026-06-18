//! DashGen GUI — app Tauri sobre o mesmo núcleo (`dashgen_core`) da CLI.
//!
//! A janela é uma página web estática (sem Node/bundler). O backend expõe dois
//! comandos: `status_credenciais` (pré-preenche o formulário) e `gerar` (roda o
//! agente, emitindo progresso ao vivo e devolvendo o HTML do dashboard para a UI
//! exibir embutido).

// Em release no Windows, evita abrir um console junto da janela.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use dashgen_core::agente;
use dashgen_core::ferramentas::Contexto;
use dashgen_core::provedores::{Credencial, Provedor, Selecao};
use dashgen_core::tipos::Idioma;

/// Configuração vinda do formulário da UI.
#[derive(Deserialize)]
struct ConfigGeracao {
    provedor: String,
    credencial: CredencialIn,
    modelo: Option<String>,
    caminho_csv: String,
    idioma: Option<String>,
}

/// Credencial vinda da UI (tagged):
/// - `{ "tipo": "api_key", "valor": "..." }` — chave colada no formulário;
/// - `{ "tipo": "ambiente" }` — usar a credencial já configurada no ambiente;
/// - `{ "tipo": "navegador" }` — login via browser (Anthropic, via `ant`), sem chave.
#[derive(Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
enum CredencialIn {
    ApiKey { valor: String },
    Ambiente,
    Navegador,
}

/// Resposta de `gerar` para a UI.
#[derive(Serialize)]
struct Saida {
    texto: String,
    caminho: String,
}

/// Quais credenciais já estão no ambiente — para pré-selecionar o provedor.
#[derive(Serialize)]
struct StatusCreds {
    anthropic: bool,
    openai: bool,
    gemini: bool,
}

#[tauri::command]
fn status_credenciais() -> StatusCreds {
    let tem = |v: &str| std::env::var(v).map(|s| !s.trim().is_empty()).unwrap_or(false);
    StatusCreds {
        anthropic: tem("ANTHROPIC_API_KEY"),
        openai: tem("OPENAI_API_KEY"),
        gemini: tem("GEMINI_API_KEY"),
    }
}

/// `true` se já existe um login da Anthropic CLI utilizável.
#[tauri::command]
fn login_status() -> bool {
    dashgen_core::provedores::login_anthropic_disponivel()
}

/// Inicia o login via browser rodando `ant auth login` (abre o navegador e
/// bloqueia até concluir). Comando síncrono → o Tauri o roda fora da UI.
#[tauri::command]
fn login_browser() -> Result<String, String> {
    let status = std::process::Command::new("ant")
        .args(["auth", "login"])
        .status()
        .map_err(|e| {
            format!("não consegui executar `ant` (instale a Anthropic CLI): {e}")
        })?;
    if status.success() {
        Ok("Login concluído.".to_string())
    } else {
        Err("o login pelo navegador não foi concluído.".to_string())
    }
}

/// Serviço usado no keychain do SO. A "conta" é o nome do provedor.
const SERVICO_KEYCHAIN: &str = "dashgen";

fn carregar_chave(provedor: &str) -> Option<String> {
    keyring::Entry::new(SERVICO_KEYCHAIN, provedor)
        .ok()?
        .get_password()
        .ok()
}

/// Salva a chave de API com segurança no keychain do sistema.
#[tauri::command]
fn salvar_chave(provedor: String, valor: String) -> Result<(), String> {
    if valor.trim().is_empty() {
        return Err("a chave está vazia.".to_string());
    }
    keyring::Entry::new(SERVICO_KEYCHAIN, &provedor)
        .map_err(|e| format!("keychain indisponível: {e}"))?
        .set_password(&valor)
        .map_err(|e| format!("não consegui salvar a chave: {e}"))
}

/// `true` se há uma chave salva no keychain para este provedor.
#[tauri::command]
fn tem_chave_salva(provedor: String) -> bool {
    carregar_chave(&provedor).is_some()
}

/// Remove a chave salva (se houver).
#[tauri::command]
fn apagar_chave(provedor: String) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICO_KEYCHAIN, &provedor)
        .map_err(|e| format!("keychain indisponível: {e}"))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("não consegui remover a chave: {e}")),
    }
}

#[tauri::command]
async fn gerar(app: AppHandle, cfg: ConfigGeracao) -> Result<Saida, String> {
    let modelo = cfg.modelo.filter(|m| !m.trim().is_empty());
    let nome = cfg.provedor;

    let provedor = match cfg.credencial {
        CredencialIn::ApiKey { valor } => Provedor::construir(Selecao {
            nome,
            credencial: Credencial::ApiKey(valor),
            modelo,
        }),
        CredencialIn::Navegador => Provedor::construir(Selecao {
            nome,
            credencial: Credencial::NavegadorAnthropic,
            modelo,
        }),
        // "Ambiente" = sem chave digitada: tenta a chave salva no keychain e,
        // se não houver, cai para a credencial do ambiente (.env / variável / ant).
        CredencialIn::Ambiente => match carregar_chave(&nome) {
            Some(k) => Provedor::construir(Selecao {
                nome,
                credencial: Credencial::ApiKey(k),
                modelo,
            }),
            None => Provedor::da_env_para(&nome, modelo),
        },
    }
    .map_err(|e| e.to_string())?;

    // O dashboard é gravado na pasta Downloads do usuário (resolvida por SO);
    // se indisponível, cai para o diretório temporário.
    let dir_saida = app.path().download_dir().unwrap_or_else(|_| std::env::temp_dir());
    let contexto = Contexto::novo(dir_saida);

    // Progresso ao vivo: cada linha vira um evento `progresso` para a UI.
    let idioma = Idioma::de_codigo(cfg.idioma.as_deref().unwrap_or("pt-br"));

    let app_log = app.clone();
    let resultado = agente::rodar(&provedor, &cfg.caminho_csv, idioma, &contexto, &mut |linha| {
        let _ = app_log.emit("progresso", linha);
    })
    .await
    .map_err(|e| e.to_string())?;

    let caminho = resultado
        .dashboard
        .ok_or_else(|| "o agente terminou sem gerar o dashboard".to_string())?;

    Ok(Saida {
        texto: resultado.texto,
        caminho: caminho.display().to_string(),
    })
}

/// Abre um arquivo no aplicativo padrão do SO (fallback garantido p/ ver o dashboard).
#[tauri::command]
fn abrir_no_navegador(caminho: String) -> Result<(), String> {
    let (cmd, args): (&str, Vec<&str>) = if cfg!(target_os = "macos") {
        ("open", vec![caminho.as_str()])
    } else if cfg!(target_os = "windows") {
        ("cmd", vec!["/C", "start", "", caminho.as_str()])
    } else {
        ("xdg-open", vec![caminho.as_str()])
    };
    std::process::Command::new(cmd)
        .args(args)
        .spawn()
        .map_err(|e| format!("não consegui abrir o navegador: {e}"))?;
    Ok(())
}

fn main() {
    // Carrega `.env` (mesma conveniência da CLI) para que o modo "ambiente" e a
    // detecção de credenciais enxerguem chaves definidas ali.
    let _ = dotenvy::dotenv();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            status_credenciais,
            login_status,
            login_browser,
            salvar_chave,
            tem_chave_salva,
            apagar_chave,
            gerar,
            abrir_no_navegador
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o DashGen");
}
