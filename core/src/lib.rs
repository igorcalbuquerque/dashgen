//! Núcleo do DashGen — o agente, independente de interface.
//!
//! Tanto a CLI (`dashgen`) quanto a GUI (`dashgen-gui`) são camadas finas sobre
//! esta biblioteca: ambas montam um [`provedores::Provedor`] e chamam
//! [`agente::rodar`]. Nada aqui sabe se está rodando num terminal ou numa janela.

pub mod agente;
pub mod erro;
pub mod ferramentas;
pub mod provedores;
pub mod tipos;
