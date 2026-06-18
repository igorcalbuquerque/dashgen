//! DashGen — agente de IA que transforma um CSV cru em um dashboard HTML.
//!
//! Multi-provedor: o mesmo loop ReAct roda sobre Anthropic, OpenAI ou Gemini.
//! No caso comum você só define UMA chave de API e roda — o provedor é
//! auto-detectado. Veja `--help`.

use dashgen_core::agente;
use dashgen_core::erro::Erro;
use dashgen_core::ferramentas::Contexto;
use dashgen_core::provedores::Provedor;
use dashgen_core::tipos::Idioma;

const CSV_PADRAO: &str = "vendas.csv";

const AJUDA: &str = "\
DashGen — CSV/planilha → dashboard HTML interativo, via agente de IA.

USO:
    dashgen [ARQUIVO]        # CSV ou planilha .xls/.xlsx/.ods; default: vendas.csv
    dashgen --help

PROVEDOR (defina UMA chave; o provedor é auto-detectado):
    ANTHROPIC_API_KEY=...    modelo padrão: claude-sonnet-4-6
    OPENAI_API_KEY=...       modelo padrão: gpt-4o
    GEMINI_API_KEY=...       modelo padrão: gemini-2.5-flash

LOGIN VIA BROWSER (Anthropic):
    Em vez de ANTHROPIC_API_KEY, rode uma vez:  ant auth login
    O DashGen detecta o login e usa o token automaticamente (com refresh).
    Requer a Anthropic CLI `ant`. OpenAI e Gemini são só por API key.

OPCIONAL:
    DASHGEN_PROVEDOR=anthropic|openai|gemini   força um provedor
                                               (necessário se houver +de 1 chave)
    DASHGEN_MODELO=<id>                         sobrescreve o modelo padrão
    DASHGEN_IDIOMA=pt-br|en                     idioma do dashboard gerado (default pt-br)

EXEMPLOS:
    export ANTHROPIC_API_KEY=sk-ant-...
    cargo run

    OPENAI_API_KEY=sk-... cargo run -- dados.csv

Dica: copie .env.example para .env e preencha lá.";

#[tokio::main]
async fn main() {
    if let Err(e) = executar().await {
        eprintln!("erro: {e}");
        eprintln!("(rode com `--help` para ver provedores e variáveis)");
        std::process::exit(1);
    }
}

async fn executar() -> Result<(), Erro> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{AJUDA}");
        return Ok(());
    }

    // `.env` é conveniência de dev; ausência não é erro.
    let _ = dotenvy::dotenv();

    let provedor = Provedor::da_env()?;

    // Primeiro argumento posicional (que não seja flag) é o caminho do CSV.
    let caminho_csv = args
        .into_iter()
        .find(|a| !a.starts_with('-'))
        .unwrap_or_else(|| CSV_PADRAO.to_string());

    eprintln!(
        "DashGen · provedor={} · modelo={} · auth={} · csv={caminho_csv}",
        provedor.nome(),
        provedor.modelo(),
        provedor.auth()
    );

    // Idioma do conteúdo gerado: DASHGEN_IDIOMA (pt-br | en), default pt-br.
    let idioma = Idioma::de_codigo(&std::env::var("DASHGEN_IDIOMA").unwrap_or_default());

    // CLI grava o dashboard no diretório atual e reporta progresso via stderr.
    let contexto = Contexto::novo(".");
    let resultado = agente::rodar(&provedor, &caminho_csv, idioma, &contexto, &mut |linha| {
        eprintln!("{linha}");
    })
    .await?;

    println!("\n{}", resultado.texto);
    if let Some(caminho) = resultado.dashboard {
        println!("\nAbra '{}' no navegador.", caminho.display());
    }
    Ok(())
}
