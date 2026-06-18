//! Integração: `analisar_dados` lendo uma planilha `.xlsx` real (via `calamine`).
//!
//! Os testes de unidade já cobrem a conversão de células e a inferência; aqui o
//! foco é a fiação ponta-a-ponta — abrir o arquivo, ler a primeira aba e produzir
//! os mesmos metadados que o CSV produziria.

use dashgen_core::ferramentas::{executar, Contexto};
use serde_json::{json, Value};

const FIXTURE_XLSX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/exemplo.xlsx");

#[test]
fn analisa_planilha_xlsx_como_csv() {
    let ctx = Contexto::novo(".");
    let resultado = executar("analisar_dados", &json!({ "caminho": FIXTURE_XLSX }), &ctx);
    assert!(!resultado.erro, "leitura falhou: {}", resultado.conteudo);

    let meta: Value = serde_json::from_str(&resultado.conteudo).expect("JSON válido");
    assert_eq!(meta["linhas"], 4, "quatro linhas de dados");

    let colunas = meta["colunas"].as_array().expect("colunas é array");
    let tipo = |nome: &str| -> &str {
        colunas
            .iter()
            .find(|c| c["nome"] == nome)
            .unwrap_or_else(|| panic!("coluna '{nome}' ausente"))["tipo"]
            .as_str()
            .unwrap()
    };

    assert_eq!(tipo("categoria"), "categorica");
    assert_eq!(tipo("regiao"), "categorica");
    assert_eq!(tipo("unidades"), "numerica");
}

#[test]
fn arquivo_inexistente_retorna_erro_sem_panicar() {
    let ctx = Contexto::novo(".");
    let resultado = executar("analisar_dados", &json!({ "caminho": "nao_existe.xlsx" }), &ctx);
    assert!(resultado.erro);
}
