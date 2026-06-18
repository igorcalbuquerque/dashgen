# DashGen

[English](README.md) · **Português**

Agente de IA em Rust que transforma um **CSV cru** em um **dashboard HTML interativo e
self-contained** (Chart.js via CDN). O agente **decide sozinho** quais gráficos fazem sentido
a partir dos *tipos reais* das colunas — nada hardcoded.

> _Feito só por diversão — um experimento prático, não um produto._

O loop de agente (ReAct) é implementado **à mão**, sem framework e **sem SDK de LLM**: falamos
raw HTTP com cada API. É **multi-provedor** — o mesmo loop roda sobre **Anthropic, OpenAI ou
Gemini**, escolhido em runtime. Duas interfaces sobre um único núcleo: a **CLI** (`dashgen`) e
uma **GUI desktop** (`dashgen-gui`, em Tauri) para Windows, Linux e macOS. O projeto é um
**workspace Cargo** com três crates: `core` (o agente), `cli` e `gui`.

![Interface gráfica do DashGen](assets/screenshot.png)

## Instalação das dependências (uma vez)

Um script instala **tudo** — toolchain Rust + as bibliotecas de sistema que a GUI exige
(WebKitGTK) — detectando seu SO/distro, sem caçar pacote por pacote:

```bash
# Linux / macOS
bash scripts/setup.sh                 # Rust + libs de sistema
bash scripts/setup.sh --with-ant      # idem + Anthropic CLI (para login via browser)
```

```powershell
# Windows (PowerShell)
./scripts/setup.ps1                   # Rust + Build Tools + WebView2
```

Cobre Arch/Manjaro, Debian/Ubuntu, Fedora/RHEL, openSUSE e macOS; é idempotente. Só a **CLI**
precisa apenas do Rust; a **GUI** precisa também das libs de sistema.

> Por que um script, e não o `cargo`? As deps de Cargo são resolvidas no build. O que falta
> são libs **de sistema** (ex.: `webkit2gtk-4.1`), que o Cargo não instala e cujos nomes
> mudam por distro. As listas manuais estão em [GUI → Pré-requisitos](#pré-requisitos).

## Início rápido (CLI)

### 1. Obtenha uma credencial

Escolha **um** provedor e pegue a chave (ou, na Anthropic, use login via browser):

| Provedor  | Onde pegar a chave                              | Variável            |
|-----------|-------------------------------------------------|---------------------|
| Anthropic | https://console.anthropic.com  (`sk-ant-…`)     | `ANTHROPIC_API_KEY` |
| OpenAI    | https://platform.openai.com    (`sk-…`)         | `OPENAI_API_KEY`    |
| Gemini    | https://aistudio.google.com (Google AI Studio)  | `GEMINI_API_KEY`    |

Alternativa só na Anthropic — **login via browser** (sem chave), pela CLI oficial `ant`:

```bash
ant auth login     # abre o browser, faz o OAuth e guarda o token (uma vez)
```

### 2. Configure a credencial

**A** ou **B** (basta UMA chave — o provedor é auto-detectado):

```bash
# A) arquivo .env (recomendado)
cp .env.example .env
# edite .env e preencha a chave do provedor escolhido

# B) variável de ambiente
export ANTHROPIC_API_KEY=sk-ant-...    # ou OPENAI_API_KEY / GEMINI_API_KEY
```

### 3. Rode

```bash
cargo run -p dashgen-cli              # usa vendas.csv
```

A primeira execução compila e baixa as dependências. Você verá uma linha de início e o agente
trabalhando, por exemplo:

```
DashGen · provedor=anthropic · modelo=claude-sonnet-4-6 · auth=api-key · csv=vendas.csv
· ferramenta: analisar_csv
· ferramenta: salvar_dashboard

Dashboard gerado com N gráficos a partir de vendas.csv.

Abra 'dashboard.html' no navegador.
```

### 4. Veja o resultado

A CLI grava **`dashboard.html`** no diretório atual. Abra:

```bash
xdg-open dashboard.html     # Linux
open dashboard.html         # macOS
```

Os gráficos refletem os **tipos das colunas** do `vendas.csv`: barras por categoria, linha na
série temporal (`data` × `receita`), histograma de uma numérica e/ou scatter de duas
numéricas. (Se abrir sem gráficos, faltou internet para o CDN do Chart.js.)

### Variações úteis

```bash
cargo run -p dashgen-cli -- caminho/para/outro.csv   # outro CSV (default: vendas.csv)
DASHGEN_PROVEDOR=openai cargo run -p dashgen-cli      # forçar o provedor (se tiver +de 1 chave)
DASHGEN_MODELO=gpt-4o-mini cargo run -p dashgen-cli   # sobrescrever o modelo padrão
cargo run -p dashgen-cli -- --help                   # todas as opções
```

Modelo padrão por provedor (sobrescrevível via `DASHGEN_MODELO`):

| Provedor  | Chave de API        | Modelo padrão        |
|-----------|---------------------|----------------------|
| Anthropic | `ANTHROPIC_API_KEY` | `claude-sonnet-4-6`  |
| OpenAI    | `OPENAI_API_KEY`    | `gpt-4o`             |
| Gemini    | `GEMINI_API_KEY`    | `gemini-2.5-flash`   |

### Teste offline (sem chave, sem rede)

```bash
cargo test -p dashgen-core     # inferência de tipos do CSV, parsing de data/número, validação de HTML
```

### Problemas comuns

| Mensagem / sintoma                               | O que fazer                                               |
|--------------------------------------------------|-----------------------------------------------------------|
| `nenhuma credencial encontrada`                  | Faça o passo 2 (defina uma chave) ou `ant auth login`.    |
| `encontrei chaves de mais de um provedor (...)`  | Defina `DASHGEN_PROVEDOR=anthropic\|openai\|gemini`.      |
| erro da API (401 / ...)                          | Chave inválida/sem crédito, ou provedor errado.           |
| dashboard abre mas sem gráficos                  | Sem internet — o CDN do Chart.js não carregou.            |
| `não consegui executar ant`                      | Login via browser exige a Anthropic CLI `ant` instalada.  |

## GUI

`dashgen-gui` é um app **Tauri** (janela nativa, webview do sistema). Você escolhe
provedor/credencial, seleciona o CSV por um diálogo nativo, clica em **Gerar**, acompanha uma
**barra de progresso** e, ao concluir, o dashboard é **salvo na sua pasta Downloads** com um
botão **Abrir no navegador**.

Credenciais na GUI: cole uma chave de API (opcionalmente **salve com segurança no keychain do
SO** para não redigitar), deixe em branco para usar o ambiente/`.env`, ou — só na Anthropic —
ative o **login via browser** (roda `ant auth login`, sem chave).

### Pré-requisitos

Recomendado: rode [`scripts/setup.sh`](#instalação-das-dependências-uma-vez). Para instalar à mão:

- **Linux**: WebKitGTK (Tauri v2). Ex.:
  - Debian/Ubuntu: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev librsvg2-dev`
  - Fedora: `sudo dnf install webkit2gtk4.1-devel gtk3-devel libsoup3-devel librsvg2-devel`
  - Arch: `sudo pacman -S webkit2gtk-4.1 gtk3 libsoup3 librsvg`
- **Windows**: WebView2 (já vem no Windows 11; no 10, instale o "Evergreen Runtime").
- **macOS**: apenas as Command Line Tools do Xcode (`xcode-select --install`).

> Salvar a chave com segurança (Linux) exige um daemon de Secret Service rodando (ex.:
> `gnome-keyring`, que o `setup.sh` instala).

### Rodar

```bash
cargo run -p dashgen-gui
```

O modo dev não exige Node nem a CLI do Tauri — o frontend é estático e fica embutido no
binário. Para gerar instaladores nativos, `cargo install tauri-cli` e `cargo tauri build` a
partir de `gui/`.

## Arquitetura

Workspace Cargo com três crates — duas interfaces finas sobre um núcleo compartilhado:

```
dashgen/ (workspace)
├── core/  ── BIBLIOTECA: o agente
│     ├── agente.rs      ── loop ReAct, 100% NEUTRO (só conhece tipos.rs)
│     ├── tipos.rs       ── tipos neutros de conversa + trait ProvedorLLM
│     ├── ferramentas.rs ── analisar_csv + salvar_dashboard (CSV só com a std)
│     └── provedores/    ── histórico neutro ⇄ wire format de cada API
│           ├── anthropic.rs (/v1/messages)
│           ├── openai.rs    (/v1/chat/completions)
│           └── gemini.rs    (:generateContent)
├── cli/   ── binário `dashgen`     (terminal; progresso por stderr)
└── gui/   ── binário `dashgen-gui` (Tauri; progresso por eventos; salva em Downloads)
```

A chave do design: **o loop nunca sabe com qual provedor — nem com qual interface — está
falando.** Ele opera sobre tipos neutros (`Mensagem`, `ChamadaFerramenta`, `ResultadoChamada`,
`Passo`) e reporta progresso por um callback. Cada provedor implementa o trait `ProvedorLLM`,
traduzindo o histórico neutro de/para o seu wire format. **Adicionar um 4º provedor** =
implementar o trait + um braço no enum `Provedor`; **trocar de interface** = nova camada fina
sobre `core`. O loop e as ferramentas não mudam.

## O loop de agente, passo a passo (material de entrevista)

A cada volta, o provedor: monta o request no seu formato a partir do histórico neutro, envia,
**reanexa o turno do assistant** ao histórico e devolve um `Passo` (`Final` ou `Chamadas`). O
loop executa as ferramentas pedidas e devolve os resultados.

- **Por que reanexar o turno do assistant?** A API é *stateless* — a cada chamada mandamos o
  histórico inteiro. Os pedidos de ferramenta precisam estar no histórico para que os
  resultados da rodada seguinte tenham referente; senão o modelo "esquece" que pediu a
  ferramenta e o id de correlação fica órfão.
- **Por que o resultado referencia o id da chamada?** Numa volta o modelo pode pedir N
  ferramentas; o id casa cada resultado com a chamada certa. (Anthropic/OpenAI dão um id
  próprio; Gemini casa por nome — então no modelo neutro usamos o nome como id.)
- **Por que o loop termina quando o provedor para de pedir ferramenta?** "Pediu ferramenta" =
  "mais um passo"; qualquer outro encerramento (`end_turn`/`stop`/...) = resposta final. Um
  teto de iterações evita loop infinito.

## As duas ferramentas

1. **`analisar_csv(caminho)`** — parsing com a `std` (split por linha/vírgula), tolerante a
   **formato financeiro/locale** (`R$`, milhar com ponto/espaço, vírgula decimal; datas ISO e
   `dd/mm/aaaa`). Retorna metadados **e agregações reais prontas para plotar**: tipo + nulos
   por coluna; para numéricas min/max/média e um `histograma` (faixas); para categóricas
   `top_categorias` com contagem; para datas o intervalo; e `series_temporais` (cada numérica
   somada por data). É isso que permite ao modelo **decidir** os gráficos a partir de dados
   reais.
2. **`salvar_dashboard(html)`** — valida boa-formação mínima (`<html>/<head>/<body>` abertos e
   fechados + `<script>` de CDN do Chart.js) e grava o arquivo (diretório atual na CLI;
   Downloads na GUI). Se inválido, **não grava** e devolve um erro descritivo para o agente
   corrigir e tentar de novo.

O system prompt exige usar **somente** os números retornados pelo `analisar_csv` (nunca
inventar dados), **um gráfico por relação** (sem duplicar) e uma seção de **Insights**.
Regressões de qualidade do dashboard normalmente se resolvem aqui — agregações mais ricas
e/ou prompt mais forte — não na renderização.

## Modelagem de tipos por provedor

Os três formatos de tool use são bem diferentes; cada módulo de provedor encapsula isso:

- **Anthropic** — content blocks polimórficos num enum serde
  `#[serde(tag = "type", rename_all = "snake_case")]`: `text` / `tool_use` / `tool_result`.
- **OpenAI** — `message.tool_calls` com `arguments` como **string JSON** (parseado na volta);
  cada resultado é uma mensagem separada `role: "tool"` com `tool_call_id`.
- **Gemini** — `contents` com papéis `user`/`model`; "parts" são objetos com campos opcionais
  (`functionCall` / `functionResponse`). Sem id de tool call (casamento por nome).

## Erros

Sem `anyhow`/`thiserror`: um enum `Erro` próprio implementa `Display` e `std::error::Error`
à mão (ver `core/src/erro.rs`), respeitando a regra de dependências mínimas do núcleo e
deixando explícito no nível de tipos tudo que pode falhar.

## Dependências

- **`core`** (o agente): mínimas — `reqwest`, `serde` + `serde_json`, `tokio`. Sem SDK de LLM
  e sem framework de agente — falar com as APIs por raw HTTP.
- **`cli`**: `dashgen-core` + `dotenvy`.
- **`gui`**: `dashgen-core` + `tauri`, `tauri-plugin-dialog`, `keyring`. A regra de
  "dependências mínimas" vale **para o núcleo**; o peso da GUI cross-platform fica isolado
  neste crate.

## Licença

MIT — veja [LICENSE](LICENSE).
