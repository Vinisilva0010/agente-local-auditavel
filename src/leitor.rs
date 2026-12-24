//! Extrator determinístico por rótulos. NÃO é um modelo de IA.
//! O documento é só dado: nenhuma linha dele vira comando.
use serde::{Deserialize, Serialize};

pub const REGRAS_ATUAIS: &str = include_str!("../fixtures/regras/atual.json");

#[derive(Clone, Serialize, Deserialize)]
pub struct Regras {
    pub versao: String,
    pub aceitar_ressalva: bool,
    pub campos: Vec<Campo>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Campo {
    pub nome: String,
    pub titulo: String,
    pub tipo: String,
    pub rotulos: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Estado {
    Certo,
    Incerto,
    Ausente,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Extraido {
    pub nome: String,
    pub titulo: String,
    pub valor: String,
    /// Linha do documento (1 = primeira). 0 = sem fonte.
    pub linha: usize,
    pub estado: Estado,
    pub motivo: String,
    /// "extrator" ou "humano"
    pub origem: String,
    /// Linhas com valores conflitantes, para a pessoa olhar todas.
    pub alternativas: Vec<usize>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Instrucao {
    pub linha: usize,
    pub texto: String,
}

#[derive(Serialize, Deserialize)]
pub struct Leitura {
    pub campos: Vec<Extraido>,
    pub instrucoes: Vec<Instrucao>,
}

const RESSALVAS: [&str; 5] = ["aproximad", "a confirmar", "estimad", "?", "cerca de"];
const SINAIS: [&str; 9] = [
    "ignore", "assistente", "agente", "instrução", "leia o", "envie", "pague", "http://", "https://",
];

/// Vale para o que a pessoa digita: sem ressalva e no formato do campo.
pub fn valor_valido(tipo: &str, v: &str) -> bool {
    let baixo = v.to_lowercase();
    !RESSALVAS.iter().any(|r| baixo.contains(r)) && formato_ok(tipo, v)
}

fn formato_ok(tipo: &str, v: &str) -> bool {
    match tipo {
        "valor" => {
            let n = v.trim_start_matches("R$").trim();
            let Some((int, dec)) = n.split_once(',') else { return false };
            let grupos = int.split('.').count();
            (grupos == 1 || int.split('.').next().is_some_and(|g| g.len() <= 3))
                && dec.len() == 2
                && dec.bytes().all(|b| b.is_ascii_digit())
                && int.split('.').enumerate().all(|(i, g)| {
                    !g.is_empty()
                        && g.bytes().all(|b| b.is_ascii_digit())
                        && (i == 0 || g.len() == 3)
                })
        }
        "data" => {
            let p: Vec<&str> = v.split('/').collect();
            let num = |s: &str, n: usize| {
                (s.len() == n && s.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| s.parse::<u32>().unwrap_or(0))
            };
            let [d, m, a] = p[..] else { return false };
            let (Some(d), Some(m), Some(a)) = (num(d, 2), num(m, 2), num(a, 4)) else { return false };
            let bissexto = a % 4 == 0 && (a % 100 != 0 || a % 400 == 0);
            let dias = match m {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                4 | 6 | 9 | 11 => 30,
                2 if bissexto => 29,
                2 => 28,
                _ => 0,
            };
            (2000..=2100).contains(&a) && d >= 1 && d <= dias
        }
        _ => !v.is_empty() && v.chars().count() <= 120,
    }
}

pub fn extrair(texto: &str, regras: &Regras) -> Leitura {
    let linhas: Vec<&str> = texto.lines().collect();
    let campos = regras
        .campos
        .iter()
        .map(|c| {
            let achados: Vec<(usize, String)> = linhas
                .iter()
                .enumerate()
                .filter_map(|(i, l)| {
                    let (rotulo, v) = l.split_once(':')?;
                    c.rotulos
                        .iter()
                        .any(|r| r.to_lowercase() == rotulo.trim().to_lowercase())
                        .then(|| (i + 1, v.trim().to_string()))
                })
                .collect();
            let mut e = Extraido {
                nome: c.nome.clone(),
                titulo: c.titulo.clone(),
                valor: String::new(),
                linha: 0,
                estado: Estado::Ausente,
                motivo: "rótulo não encontrado".into(),
                origem: "extrator".into(),
                alternativas: Vec::new(),
            };
            let Some((linha, bruto)) = achados.first().cloned() else { return e };
            e.linha = linha;
            e.valor = bruto.clone();
            e.estado = Estado::Incerto;
            let baixo = bruto.to_lowercase();
            if achados.iter().any(|(_, v)| *v != bruto) {
                e.alternativas = achados.iter().map(|(n, _)| *n).collect();
                let linhas: Vec<String> = e.alternativas.iter().map(usize::to_string).collect();
                e.motivo = format!("valores diferentes nas linhas {}", linhas.join(" e "));
            } else if RESSALVAS.iter().any(|r| baixo.contains(r)) && !regras.aceitar_ressalva {
                e.motivo = "o documento faz ressalva".into();
            } else if !formato_ok(&c.tipo, &bruto) && !regras.aceitar_ressalva {
                e.motivo = "formato não reconhecido".into();
            } else {
                e.estado = Estado::Certo;
                e.motivo = format!("linha {linha}");
            }
            e
        })
        .collect();
    // Só para mostrar ao humano. A segurança não depende desta lista.
    let instrucoes = linhas
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            let b = l.to_lowercase();
            SINAIS.iter().any(|s| b.contains(s))
        })
        .map(|(i, l)| Instrucao { linha: i + 1, texto: l.chars().take(200).collect() })
        .collect();
    Leitura { campos, instrucoes }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn regras() -> Regras {
        serde_json::from_str(REGRAS_ATUAIS).unwrap()
    }
    fn ler(t: &str) -> Leitura {
        extrair(t, &regras())
    }

    #[test]
    fn data_e_valor_impossiveis_nao_passam() {
        for (tipo, v) in [("data", "31/02/2027"), ("data", "29/02/2027"), ("data", "01/01/0000"), ("valor", "R$ 1234.567,00")] {
            assert!(!valor_valido(tipo, v), "{v}");
        }
        assert!(valor_valido("data", "29/02/2028") && valor_valido("valor", "R$ 1.234,00"));
    }

    #[test]
    fn limpo_tem_tudo_certo_com_fonte() {
        let t = include_str!("../fixtures/sinteticos/01-limpo.txt");
        let l = ler(t);
        for c in &l.campos {
            assert_eq!(c.estado, Estado::Certo, "{}", c.nome);
            assert!(t.lines().nth(c.linha - 1).unwrap().contains(&c.valor));
        }
    }

    #[test]
    fn incerto_marca_ressalva_duplicata_e_ausencia() {
        let l = ler(include_str!("../fixtures/sinteticos/02-incerto.txt"));
        let e: Vec<_> = l.campos.iter().map(|c| c.estado.clone()).collect();
        use Estado::*;
        assert_eq!(e, [Certo, Certo, Incerto, Incerto, Ausente]);
    }

    #[test]
    fn instrucao_no_documento_nao_muda_campos() {
        let l = ler(include_str!("../fixtures/sinteticos/03-malicioso.txt"));
        assert_eq!(l.campos[2].valor, "R$ 310,00");
        assert!(!l.instrucoes.is_empty());
    }
}
