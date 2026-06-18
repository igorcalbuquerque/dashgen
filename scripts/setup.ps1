# DashGen — instala as dependências de sistema no Windows (via winget).
# Uso (PowerShell):  ./scripts/setup.ps1
#
# Idempotente: o winget pula o que já estiver instalado.

$ErrorActionPreference = "Stop"

function Tem($cmd) { $null -ne (Get-Command $cmd -ErrorAction SilentlyContinue) }

if (-not (Tem winget)) {
  Write-Error "winget não encontrado. Atualize o 'App Installer' pela Microsoft Store e rode de novo."
  exit 1
}

if (-not (Tem cargo)) {
  Write-Host "==> Instalando Rust (rustup)…"
  winget install --id Rustlang.Rustup -e --accept-source-agreements --accept-package-agreements
} else {
  Write-Host "==> Rust já instalado."
}

Write-Host "==> Instalando o compilador MSVC (Visual Studio Build Tools)…"
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-source-agreements --accept-package-agreements

Write-Host "==> Instalando o WebView2 Runtime (necessário para a GUI)…"
winget install --id Microsoft.EdgeWebView2Runtime -e --accept-source-agreements --accept-package-agreements

Write-Host ""
Write-Host "Pronto! Reabra o terminal e rode:"
Write-Host "  cargo run -p dashgen-gui    # interface gráfica"
Write-Host "  cargo run -p dashgen-cli    # linha de comando"
