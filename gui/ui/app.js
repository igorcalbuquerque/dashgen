// Frontend do DashGen. Sem framework/bundler: usa os globais do Tauri
// (habilitados por `withGlobalTauri` no tauri.conf.json).
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const dialog = window.__TAURI__.dialog;

const el = (id) => document.getElementById(id);
const provedor = el("provedor");
const campoBrowser = el("campo-browser");
const usarBrowser = el("usar-browser");
const blocoLogin = el("bloco-login");
const botaoLogin = el("login");
const loginStatus = el("login-status");
const campoChave = el("campo-chave");
const chave = el("chave");
const campoSalvar = el("campo-salvar");
const salvar = el("salvar");
const blocoSalva = el("bloco-salva");
const botaoRemover = el("remover");
const modelo = el("modelo");
const csv = el("csv");
const botaoEscolher = el("escolher");
const botaoGerar = el("gerar");
const dica = el("dica");
const erro = el("erro");
const progresso = el("progresso");
const status = el("status");
const secaoResultado = el("secao-resultado");
const textoFinal = el("texto-final");
const caminhoSalvo = el("caminho-salvo");
const botaoAbrir = el("abrir");

// Caminho do último dashboard gerado (para o botão "Abrir no navegador").
let ultimoCaminho = "";
botaoAbrir.addEventListener("click", () => {
  if (ultimoCaminho) invoke("abrir_no_navegador", { caminho: ultimoCaminho });
});

// Quais provedores já têm chave no ambiente/.env (preenchido por detectar()).
let detectado = { anthropic: false, openai: false, gemini: false };

function atualizarDica() {
  const p = provedor.value;
  if (usarBrowser.checked) {
    dica.textContent = "Login via navegador (Anthropic) — sem chave de API.";
  } else if (detectado[p]) {
    dica.textContent = "Credencial detectada no ambiente — pode deixar a chave em branco.";
  } else {
    dica.textContent = "Cole a chave, ou defina a variável de ambiente do provedor.";
  }
}

// Mostra/esconde os controles conforme provedor e modo de login.
function atualizarUI() {
  const ehAnthropic = provedor.value === "anthropic";
  campoBrowser.classList.toggle("oculto", !ehAnthropic);
  if (!ehAnthropic) usarBrowser.checked = false;

  const browser = usarBrowser.checked;
  campoChave.classList.toggle("oculto", browser); // login via browser não pede chave
  campoSalvar.classList.toggle("oculto", browser);
  blocoLogin.classList.toggle("oculto", !browser);

  atualizarDica();
  if (browser) verificarLogin();
  atualizarSalva();
}

// Mostra o indicador "✓ chave salva" se houver uma no keychain para o provedor.
async function atualizarSalva() {
  if (usarBrowser.checked) {
    blocoSalva.classList.add("oculto");
    return;
  }
  try {
    const salva = await invoke("tem_chave_salva", { provedor: provedor.value });
    blocoSalva.classList.toggle("oculto", !salva);
  } catch (_) {
    blocoSalva.classList.add("oculto");
  }
}

provedor.addEventListener("change", atualizarUI);
usarBrowser.addEventListener("change", atualizarUI);

botaoRemover.addEventListener("click", async () => {
  try {
    await invoke("apagar_chave", { provedor: provedor.value });
  } catch (e) {
    mostrarErro(typeof e === "string" ? e : JSON.stringify(e));
  }
  atualizarSalva();
});

async function verificarLogin() {
  loginStatus.textContent = "verificando…";
  try {
    const ok = await invoke("login_status");
    loginStatus.textContent = ok ? "✓ já logado" : "não logado — clique para entrar";
  } catch (_) {
    loginStatus.textContent = "";
  }
}

botaoLogin.addEventListener("click", async () => {
  loginStatus.textContent = "abrindo o navegador…";
  try {
    await invoke("login_browser");
  } catch (e) {
    mostrarErro(typeof e === "string" ? e : JSON.stringify(e));
  }
  verificarLogin();
});

// Pré-seleciona o provedor cuja credencial já está no ambiente.
async function detectar() {
  try {
    detectado = await invoke("status_credenciais");
    const primeiro = ["anthropic", "openai", "gemini"].find((p) => detectado[p]);
    if (primeiro) provedor.value = primeiro;
  } catch (_) {
    // sem problemas — segue com os defaults do formulário.
  }
  atualizarUI();
}

botaoEscolher.addEventListener("click", async () => {
  const escolhido = await dialog.open({
    multiple: false,
    filters: [{ name: "CSV", extensions: ["csv"] }],
  });
  if (typeof escolhido === "string") csv.value = escolhido;
});

// Progresso ao vivo: a barra fica animada e o status mostra a etapa atual.
listen("progresso", (evento) => {
  status.textContent = String(evento.payload).replace(/^·\s*/, "");
});

function mostrarErro(msg) {
  erro.textContent = msg;
  erro.classList.remove("oculto");
}

botaoGerar.addEventListener("click", async () => {
  erro.classList.add("oculto");
  secaoResultado.classList.add("oculto");

  if (!csv.value) {
    mostrarErro("Escolha um arquivo CSV.");
    return;
  }

  let credencial;
  if (usarBrowser.checked) {
    credencial = { tipo: "navegador" }; // login via browser, sem chave
  } else if (chave.value.trim()) {
    if (salvar.checked) {
      try {
        await invoke("salvar_chave", { provedor: provedor.value, valor: chave.value });
      } catch (e) {
        // não fatal: segue usando a chave digitada nesta execução
        mostrarErro("não consegui salvar a chave: " + (typeof e === "string" ? e : JSON.stringify(e)));
      }
    }
    credencial = { tipo: "api_key", valor: chave.value };
  } else {
    credencial = { tipo: "ambiente" }; // backend tenta a chave salva, depois o ambiente
  }

  botaoGerar.disabled = true;
  botaoGerar.textContent = "Gerando…";
  status.textContent = "Iniciando…";
  progresso.classList.remove("oculto"); // barra de progresso animada
  try {
    const saida = await invoke("gerar", {
      cfg: {
        provedor: provedor.value,
        credencial,
        modelo: modelo.value || null,
        caminho_csv: csv.value,
      },
    });
    textoFinal.textContent = saida.texto;
    ultimoCaminho = saida.caminho;
    caminhoSalvo.textContent = "Salvo em: " + saida.caminho;
    secaoResultado.classList.remove("oculto");
    atualizarSalva(); // reflete a chave recém-salva
  } catch (e) {
    mostrarErro(typeof e === "string" ? e : JSON.stringify(e));
  } finally {
    progresso.classList.add("oculto");
    botaoGerar.disabled = false;
    botaoGerar.textContent = "Gerar dashboard";
  }
});

detectar();
