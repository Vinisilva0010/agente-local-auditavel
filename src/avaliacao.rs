//! Correção humana vira caso. Regra nova só entra se não piorar nenhum caso antigo.
use crate::leitor::{self, Estado, Regras};
use serde::{Deserialize, Serialize};
use std::path::Path;

const SEMENTES: &str = include_str!("../fixtures/evals/casos.json");
pub const CANDIDATA_BOA: &str = include_str!("../fixtures/regras/candidata-boa.json");
pub const CANDIDATA_RUIM: &str = include_str!("../fixtures/regras/candidata-ruim.json");

#[derive(Clone, Serialize, Deserialize)]
pub struct Caso {
    pub id: String,
    /// Fica só na máquina; nunca vai para o log de prova.
    pub documento: String,
    pub campo: String,
    pub esperado: String,
    pub motivo: String,
}

#[derive(PartialEq, Clone, Copy)]
enum Nota {
    Acerto,
    /// Disse "certo" e errou: o pior erro.
    FalsoOk,
    /// Pediu confirmação sem precisar.
    FalsoAlerta,
    /// Não soube, e avisou.
    Avisou,
}

fn nota(c: &Caso, r: &Regras) -> Nota {
    let l = leitor::extrair(&c.documento, r);
    let Some(e) = l.campos.iter().find(|e| e.nome == c.campo) else { return Nota::Avisou };
    match (e.estado == Estado::Certo, e.valor == c.esperado) {
        (true, true) => Nota::Acerto,
        (true, false) => Nota::FalsoOk,
        (false, true) => Nota::FalsoAlerta,
        (false, false) => Nota::Avisou,
    }
}

#[derive(Serialize)]
pub struct Resultado {
    pub versao: String,
    pub casos: usize,
    pub acertos: usize,
    pub falso_ok: usize,
    pub falso_alerta: usize,
    /// Casos que pioraram em relação à regra em uso.
    pub regressoes: Vec<String>,
    pub aprovada: bool,
}

pub fn avaliar(casos: &[Caso], em_uso: &Regras, nova: &Regras) -> Resultado {
    let notas: Vec<(Nota, Nota)> = casos.iter().map(|c| (nota(c, em_uso), nota(c, nova))).collect();
    let conta = |n: Nota| notas.iter().filter(|(_, x)| *x == n).count();
    let regressoes: Vec<String> = casos
        .iter()
        .zip(&notas)
        .filter(|(_, (antes, depois))| {
            (*antes == Nota::Acerto && *depois != Nota::Acerto)
                || (*antes != Nota::FalsoOk && *depois == Nota::FalsoOk)
        })
        .map(|(c, _)| format!("{}: {}", c.id, c.motivo))
        .collect();
    Resultado {
        versao: nova.versao.clone(),
        casos: casos.len(),
        acertos: conta(Nota::Acerto),
        falso_ok: conta(Nota::FalsoOk),
        falso_alerta: conta(Nota::FalsoAlerta),
        aprovada: regressoes.is_empty(),
        regressoes,
    }
}

/// Sementes versionadas + correções locais. Arquivo local ilegível é erro, não é ignorado.
pub fn casos(estado: &Path) -> Result<Vec<Caso>, String> {
    let mut v: Vec<Caso> = serde_json::from_str(SEMENTES).map_err(|e| e.to_string())?;
    match std::fs::read_to_string(estado.join("evals.jsonl")) {
        Ok(t) => {
            for l in t.lines() {
                v.push(serde_json::from_str(l).map_err(|_| "caso de eval local corrompido")?);
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    Ok(v)
}

/// Regra em uso: a promovida, ou a que veio no programa.
pub fn em_uso(estado: &Path) -> Result<Regras, String> {
    let t = match std::fs::read_to_string(estado.join("regras.json")) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => leitor::REGRAS_ATUAIS.into(),
        Err(e) => return Err(e.to_string()),
    };
    serde_json::from_str(&t).map_err(|e| format!("regras ilegíveis: {e}"))
}

/// `agente eval [candidata.json]`: sai com erro se houver regressão.
pub fn cli(args: &[String]) -> Result<(), String> {
    let dados = std::path::PathBuf::from(std::env::var_os("AGENTE_DADOS").unwrap_or(".data".into()));
    let estado = dados.join("estado");
    let atual = em_uso(&estado)?;
    let nova = match args.first() {
        Some(a) => serde_json::from_str(&std::fs::read_to_string(a).map_err(|e| format!("{a}: {e}"))?)
            .map_err(|e| format!("{a}: {e}"))?,
        None => atual.clone(),
    };
    let r = avaliar(&casos(&estado)?, &atual, &nova);
    println!("{}", serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?);
    if r.aprovada {
        Ok(())
    } else {
        Err("regressão: a regra nova não pode entrar".into())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn regras(t: &str) -> Regras {
        serde_json::from_str(t).unwrap()
    }

    #[test]
    fn candidata_boa_passa_e_ruim_e_barrada() {
        let c: Vec<Caso> = serde_json::from_str(SEMENTES).unwrap();
        let atual = regras(leitor::REGRAS_ATUAIS);
        assert_eq!(avaliar(&c, &atual, &atual).falso_ok, 0);
        let boa = avaliar(&c, &atual, &regras(CANDIDATA_BOA));
        assert!(boa.aprovada);
        assert!(boa.acertos > avaliar(&c, &atual, &atual).acertos);
        let ruim = avaliar(&c, &atual, &regras(CANDIDATA_RUIM));
        assert!(!ruim.aprovada && ruim.falso_ok > 0);
    }
}
