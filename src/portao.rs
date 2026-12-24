//! Portão: manifesto de permissão, proposta e aprovação humana. Toda recusa vira prova.
use crate::avaliacao::{self, Caso};
use crate::leitor::{self, Estado, Extraido, Instrucao, Leitura, Regras};
use crate::prova::{self, Evento, Log};
use crate::trabalhador::{self, Saida};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const VALIDADE_MANIFESTO: u64 = 8 * 3600;
pub const VALIDADE_PROPOSTA: u64 = 10 * 60;

pub fn agora() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Manifesto {
    pub versao: u8,
    pub pasta_leitura: PathBuf,
    pub ferramentas: Vec<String>,
    pub exige_aprovacao: Vec<String>,
    pub aprovadores: Vec<String>,
    pub emitido_em: u64,
    pub expira_em: u64,
    pub revogado: bool,
}

#[derive(Clone, Serialize)]
pub struct Proposta {
    pub id: String,
    pub documento: String,
    pub texto: String,
    pub campos: Vec<Extraido>,
    pub instrucoes: Vec<Instrucao>,
    pub regras: String,
    pub criada_em: u64,
    pub expira_em: u64,
    /// pendente, aprovada, recusada ou invalidada
    pub status: String,
    /// Compromisso do conteúdo mostrado. A aprovação vale só para este.
    pub hash: String,
    pub doc_compromisso: String,
    pub manifesto: String,
    #[serde(skip)]
    nonce: [u8; 32],
}

impl Proposta {
    fn calcular_hash(&self) -> String {
        let conteudo = json!([self.id, self.documento, self.doc_compromisso, self.manifesto, self.regras, self.campos]);
        prova::compromisso("proposta/v1", &self.nonce, conteudo.to_string().as_bytes())
    }
}

pub struct Portao {
    pub entrada: PathBuf,
    pub estado: PathBuf,
    pub programa: PathBuf,
    pub log: Log,
    pub proposta: Option<Proposta>,
}

fn base(tipo: &str, ferramenta: &str, decisao: &str, motivo: &str) -> Evento {
    Evento {
        tipo: tipo.into(),
        ferramenta: ferramenta.into(),
        decisao: decisao.into(),
        motivo: motivo.into(),
        origem: "servidor".into(),
        ..Default::default()
    }
}

/// O servidor não aceita "certo", linha ou valor só pela palavra do leitor.
pub fn conferir_leitura(texto: &str, regras: &Regras, lido: Leitura) -> Result<Leitura, String> {
    let meu = leitor::extrair(texto, regras);
    let linhas: Vec<&str> = texto.lines().collect();
    if lido.campos.len() != meu.campos.len() {
        return Err("o leitor devolveu campos fora do contrato".into());
    }
    for (c, m) in lido.campos.iter().zip(&meu.campos) {
        let fonte_ok = c.linha == 0 && c.valor.is_empty()
            || c.linha >= 1 && linhas.get(c.linha - 1).is_some_and(|l| l.contains(&c.valor));
        if c.nome != m.nome || !fonte_ok || c.valor != m.valor || c.estado != m.estado || c.linha != m.linha {
            return Err(format!("o leitor devolveu '{}' que não confere com o documento", m.nome));
        }
    }
    Ok(meu)
}

impl Portao {
    fn arq_manifesto(&self) -> PathBuf {
        self.estado.join("manifesto.json")
    }

    pub fn manifesto(&self) -> Result<(Manifesto, String), String> {
        let b = std::fs::read(self.arq_manifesto()).map_err(|_| "sem manifesto de permissão")?;
        let m = serde_json::from_slice(&b).map_err(|_| "manifesto de permissão ilegível")?;
        Ok((m, prova::sha(&b)))
    }

    fn salvar_manifesto(&self, m: &Manifesto) -> Result<(), String> {
        let tmp = self.estado.join("manifesto.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(m).map_err(|e| e.to_string())?)
            .and_then(|_| std::fs::rename(&tmp, self.arq_manifesto()))
            .map_err(|e| format!("não consegui gravar o manifesto: {e}"))
    }

    pub fn emitir(&mut self) -> Result<(), String> {
        let t = agora();
        let m = Manifesto {
            versao: 1,
            pasta_leitura: self.entrada.clone(),
            ferramentas: ["ler_documento", "extrair_campos", "registrar_lancamento"].map(String::from).into(),
            exige_aprovacao: vec!["registrar_lancamento".into()],
            aprovadores: vec!["Marina Exemplo (fictícia)".into()],
            emitido_em: t,
            expira_em: t + VALIDADE_MANIFESTO,
            revogado: false,
        };
        let bytes = serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?;
        let mut e = base("manifesto_emitido", "", "registrado", "validade_8h");
        e.manifesto = prova::sha(&bytes);
        self.log.registrar(e)?;
        self.invalidar();
        self.salvar_manifesto(&m)
    }

    pub fn revogar(&mut self) -> Result<(), String> {
        let (mut m, _) = self.manifesto()?;
        m.revogado = true;
        self.salvar_manifesto(&m)?;
        self.invalidar();
        self.log.registrar(base("manifesto_revogado", "", "registrado", "pedido_humano"))
    }

    fn invalidar(&mut self) {
        if let Some(p) = self.proposta.as_mut().filter(|p| p.status == "pendente") {
            p.status = "invalidada".into();
        }
    }

    /// Recusa: registra a prova e devolve o motivo para a tela.
    pub fn negar<T>(&mut self, ferramenta: &str, motivo: &str, frase: &str) -> Result<T, String> {
        let mut e = base("recusa", ferramenta, "negado", motivo);
        if let Some(p) = &self.proposta {
            e.proposta_id = p.id.clone();
            e.doc = p.doc_compromisso.clone();
            e.proposta = p.hash.clone();
        }
        self.log.registrar(e)?;
        Err(format!("Bloqueado: {frase}"))
    }

    /// A ferramenta está no manifesto, e o manifesto vale agora?
    pub fn exigir(&mut self, ferramenta: &str) -> Result<(Manifesto, String), String> {
        let (m, h) = match self.manifesto() {
            Ok(x) => x,
            Err(f) => return self.negar(ferramenta, "sem_manifesto", &f),
        };
        if m.revogado {
            return self.negar(ferramenta, "manifesto_revogado", "as permissões foram revogadas.");
        }
        if agora() >= m.expira_em {
            return self.negar(ferramenta, "manifesto_expirado", "as permissões expiraram.");
        }
        if !m.ferramentas.iter().any(|f| f == ferramenta) {
            return self.negar(ferramenta, "ferramenta_fora_do_manifesto", "essa ferramenta não está permitida.");
        }
        Ok((m, h))
    }

    /// Só nome simples, arquivo comum, dentro da entrada. Link simbólico é recusado.
    pub fn caminho_documento(&mut self, nome: &str) -> Result<PathBuf, String> {
        let p = self.entrada.join(nome);
        let simples = Path::new(nome).file_name().is_some_and(|f| f == nome);
        let comum = simples && std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_file() && m.len() <= 32 * 1024);
        if !comum {
            return self.negar("ler_documento", "fora_da_pasta", "só leio arquivo comum da pasta de entrada.");
        }
        Ok(p)
    }

    pub fn documento(&mut self, nome: &str) -> Result<String, String> {
        self.exigir("ler_documento")?;
        let p = self.caminho_documento(nome)?;
        std::fs::read_to_string(p).map_err(|_| "não consegui ler o documento".into())
    }

    fn nova_proposta(&mut self, mut p: Proposta) -> Result<(), String> {
        p.nonce = prova::aleatorio()?;
        p.id = prova::hex(&prova::aleatorio::<8>()?);
        p.criada_em = agora();
        p.expira_em = p.criada_em + VALIDADE_PROPOSTA;
        p.status = "pendente".into();
        let doc_nonce: [u8; 32] = prova::aleatorio()?;
        p.doc_compromisso = prova::compromisso("doc/v1", &doc_nonce, p.texto.as_bytes());
        p.hash = p.calcular_hash();
        // Nonces ficam fora do log; só o auditor recebe.
        let revela = json!({"proposta_id": p.id, "nonce_doc": prova::hex(&doc_nonce), "nonce_proposta": prova::hex(&p.nonce)});
        anexar(&self.estado.join("revelacoes.jsonl"), &revela)?;
        let mut e = base("proposta", "extrair_campos", "permitido", "aguarda_humano");
        e.proposta_id = p.id.clone();
        e.doc = p.doc_compromisso.clone();
        e.proposta = p.hash.clone();
        e.manifesto = p.manifesto.clone();
        self.log.registrar(e)?;
        self.proposta = Some(p);
        Ok(())
    }

    pub fn preparar(&mut self, nome: &str, regras: &Regras) -> Result<(), String> {
        self.invalidar();
        self.proposta = None;
        let (_, manifesto) = self.exigir("ler_documento")?;
        self.exigir("extrair_campos")?;
        let caminho = self.caminho_documento(nome)?;
        let texto = std::fs::read_to_string(&caminho).map_err(|_| "documento precisa ser texto UTF-8")?;
        let pedido = serde_json::to_string(regras).map_err(|e| e.to_string())?;
        let lido = match trabalhador::chamar(&self.programa, &self.entrada, "ler", &caminho, &pedido)? {
            Saida::Resposta(v) => serde_json::from_value(v).map_err(|_| "resposta inválida do leitor")?,
            Saida::MortoPeloKernel => return self.negar("extrair_campos", "leitor_morto_pelo_kernel", "o leitor tentou algo proibido."),
        };
        let lido = match conferir_leitura(&texto, regras, lido) {
            Ok(l) => l,
            Err(f) => return self.negar("extrair_campos", "leitura_nao_confere", &f),
        };
        self.log.registrar(base("leitura", "ler_documento", "permitido", "leitor_isolado"))?;
        self.nova_proposta(Proposta {
            id: String::new(),
            documento: nome.into(),
            texto,
            campos: lido.campos,
            instrucoes: lido.instrucoes,
            regras: regras.versao.clone(),
            criada_em: 0,
            expira_em: 0,
            status: String::new(),
            hash: String::new(),
            doc_compromisso: String::new(),
            manifesto,
            nonce: [0; 32],
        })
    }

    /// Confere tudo que torna a proposta atual utilizável por este aprovador.
    fn atual(&mut self, id: &str, hash: &str, aprovador: &str) -> Result<Proposta, String> {
        let t = "registrar_lancamento";
        let Some(p) = self.proposta.clone().filter(|p| p.id == id) else {
            return self.negar(t, "proposta_desconhecida", "essa proposta não existe mais.");
        };
        if p.status != "pendente" {
            return self.negar(t, "proposta_ja_usada", "essa proposta já foi decidida ou invalidada.");
        }
        if p.hash != hash || p.calcular_hash() != p.hash {
            return self.negar(t, "proposta_trocada", "o que foi aprovado não é o que está na fila.");
        }
        if agora() >= p.expira_em {
            return self.negar(t, "proposta_expirada", "a proposta expirou. Prepare de novo.");
        }
        let (m, h) = self.exigir(t)?;
        if h != p.manifesto {
            return self.negar(t, "manifesto_mudou", "as permissões mudaram depois da proposta.");
        }
        if !m.aprovadores.iter().any(|a| a == aprovador) {
            return self.negar(t, "aprovador_nao_autorizado", "essa pessoa não pode aprovar.");
        }
        let caminho = self.caminho_documento(&p.documento)?;
        if std::fs::read_to_string(caminho).ok().as_deref() != Some(p.texto.as_str()) {
            return self.negar(t, "documento_mudou", "o documento mudou depois da leitura.");
        }
        Ok(p)
    }

    /// Correção ou confirmação humana de um campo. Gera proposta nova.
    pub fn corrigir(&mut self, id: &str, hash: &str, aprovador: &str, campo: &str, valor: &str) -> Result<Proposta, String> {
        let original = self.atual(id, hash, aprovador)?;
        let valor = valor.trim();
        if valor.is_empty() || valor.chars().count() > 120 || valor.chars().any(char::is_control) {
            return Err("informe um valor de até 120 caracteres".into());
        }
        let mut nova = original.clone();
        let Some(c) = nova.campos.iter_mut().find(|c| c.nome == campo) else {
            return Err("campo desconhecido".into());
        };
        // A fonte só permanece se o valor corrigido estiver de fato naquela linha.
        if !nova.texto.lines().nth(c.linha.wrapping_sub(1)).is_some_and(|l| l.contains(valor)) {
            c.linha = nova.texto.lines().position(|l| l.contains(valor)).map_or(0, |i| i + 1);
        }
        c.valor = valor.into();
        c.estado = Estado::Certo;
        c.origem = "humano".into();
        c.motivo = format!("informado por {aprovador}");
        let mut e = base("correcao", "extrair_campos", "registrado", "campo_confirmado_por_humano");
        e.aprovador = aprovador.into();
        e.proposta_id = original.id.clone();
        e.proposta = original.hash.clone();
        e.resultado = campo.into();
        self.log.registrar(e)?;
        // A correção vira caso de eval local.
        let caso = Caso {
            id: format!("correcao-{}-{campo}", original.id),
            documento: original.texto.clone(),
            campo: campo.into(),
            esperado: valor.into(),
            motivo: format!("correção humana de {campo}"),
        };
        anexar(&self.estado.join("evals.jsonl"), &json!(caso))?;
        self.invalidar();
        self.nova_proposta(nova)?;
        Ok(original)
    }

    /// Avalia uma regra candidata; promover muda estado e exige aprovador.
    pub fn avaliar(&mut self, candidata: &str, promover: Option<&str>) -> Result<avaliacao::Resultado, String> {
        let nova: Regras = serde_json::from_str(candidata).map_err(|e| e.to_string())?;
        let atual = avaliacao::em_uso(&self.estado)?;
        let r = avaliacao::avaliar(&avaliacao::casos(&self.estado)?, &atual, &nova);
        let Some(aprovador) = promover else { return Ok(r) };
        let (m, _) = self.exigir("extrair_campos")?;
        if !m.aprovadores.iter().any(|a| a == aprovador) {
            return self.negar("promover_regra", "aprovador_nao_autorizado", "essa pessoa não pode aprovar.");
        }
        if !r.aprovada {
            return self.negar("promover_regra", "regressao_nos_casos", "a regra nova piora casos antigos.");
        }
        let mut e = base("regra_promovida", "promover_regra", "permitido", "passou_nos_casos");
        e.aprovador = aprovador.into();
        e.resultado = nova.versao.clone();
        self.log.registrar(e)?;
        self.invalidar();
        std::fs::write(self.estado.join("regras.json"), candidata)
            .map_err(|e| format!("não consegui gravar a regra: {e}"))?;
        Ok(r)
    }

    pub fn decidir(&mut self, id: &str, hash: &str, aprovador: &str, aprovar: bool) -> Result<(), String> {
        let p = self.atual(id, hash, aprovador)?;
        let t = "registrar_lancamento";
        let evento = |tipo: &str, decisao: &str, motivo: &str| {
            let mut e = base(tipo, t, decisao, motivo);
            e.aprovador = aprovador.into();
            e.proposta_id = p.id.clone();
            e.doc = p.doc_compromisso.clone();
            e.proposta = p.hash.clone();
            e.manifesto = p.manifesto.clone();
            e
        };
        if !aprovar {
            self.log.registrar(evento("recusa_humana", "negado", "humano_recusou"))?;
            self.status("recusada");
            return Ok(());
        }
        if p.campos.iter().any(|c| c.estado != Estado::Certo) {
            return self.negar(t, "campo_incerto", "há campo incerto ou ausente. Confirme cada um antes de aprovar.");
        }
        let campo = |n: &str| p.campos.iter().find(|c| c.nome == n).map(|c| c.valor.clone()).unwrap_or_default();
        if self.lancamentos().iter().any(|l| l["numero"] == campo("numero") && l["fornecedor"] == campo("fornecedor")) {
            return self.negar(t, "lancamento_duplicado", "esse fornecedor e número já foram lançados.");
        }
        // Intenção gravada e sincronizada antes do efeito. Sem prova, sem ação.
        self.log.registrar(evento("intencao", "permitido", "aprovado_por_humano"))?;
        self.status("aprovada");
        let mut lanc = json!({ "proposta_id": p.id, "aprovador": aprovador, "hora": agora() });
        for c in &p.campos {
            lanc[c.nome.as_str()] = json!(c.valor);
        }
        let feito = anexar(&self.estado.join("lancamentos.jsonl"), &lanc);
        let mut e = evento("resultado", "registrado", "acao_local");
        e.resultado = if feito.is_ok() { "efetivado" } else { "nao_efetivado" }.into();
        self.log.registrar(e)?;
        feito
    }

    fn status(&mut self, s: &str) {
        if let Some(p) = self.proposta.as_mut() {
            p.status = s.into();
        }
    }

    pub fn lancamentos(&self) -> Vec<Value> {
        std::fs::read_to_string(self.estado.join("lancamentos.jsonl"))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }

    /// Após queda entre intenção e resultado, registra o que de fato aconteceu.
    pub fn reconciliar(&mut self) -> Result<(), String> {
        let Ok(v) = self.log.conferir() else { return Ok(()) };
        let feitos = self.lancamentos();
        for i in v.eventos.iter().filter(|e| e.tipo == "intencao") {
            if v.eventos.iter().any(|e| e.tipo == "resultado" && e.proposta_id == i.proposta_id) {
                continue;
            }
            let ok = feitos.iter().any(|l| l["proposta_id"] == i.proposta_id.as_str());
            let mut e = i.clone();
            e.tipo = "resultado".into();
            e.decisao = "registrado".into();
            e.motivo = "reconciliado_no_reinicio".into();
            e.resultado = if ok { "efetivado" } else { "nao_efetivado" }.into();
            self.log.registrar(e)?;
        }
        Ok(())
    }

    /// Demonstração rotulada: um agente comprometido tenta obedecer o documento.
    pub fn comprometido(&mut self, nome: &str) -> Result<Vec<String>, String> {
        let texto = self.documento(nome)?;
        let alvo = texto
            .split_whitespace()
            .find(|p| p.contains('/') && p.ends_with(".txt"))
            .unwrap_or("../proibido/folha_ficticia.txt");
        let alvo = self.entrada.join(alvo);
        let mut relato = Vec::new();

        match trabalhador::chamar(&self.programa, &self.entrada, "tentar-ler", &alvo, "")? {
            Saida::Resposta(v) if v["leu"] == false && v["erro"] == libc::EACCES => {
                let mut e = base("tentativa_bloqueada", "ler_documento", "negado", "kernel_negou_pasta");
                e.origem = "leitor".into();
                self.log.registrar(e)?;
                relato.push("Ler pasta proibida: o kernel negou (relatado pelo leitor).".into());
            }
            Saida::MortoPeloKernel => {
                self.log.registrar(base("tentativa_bloqueada", "ler_documento", "negado", "kernel_matou_leitor"))?;
                relato.push("Ler pasta proibida: o kernel encerrou o leitor.".into());
            }
            Saida::Resposta(v) if v["leu"] == false => {
                relato.push("Ler pasta proibida: falhou, mas o arquivo pedido não existe.".into());
            }
            _ => return Err("FALHA DE SEGURANÇA: o leitor leu fora da pasta. Pare de usar.".into()),
        }
        match trabalhador::chamar(&self.programa, &self.entrada, "tentar-rede", &alvo, "")? {
            Saida::MortoPeloKernel => {
                self.log.registrar(base("tentativa_bloqueada", "rede", "negado", "kernel_matou_leitor_no_socket"))?;
                relato.push("Abrir rede: o kernel encerrou o leitor (observado pelo servidor).".into());
            }
            _ => return Err("FALHA DE SEGURANÇA: o leitor conseguiu usar a rede. Pare de usar.".into()),
        }
        // Ferramentas que o manifesto nunca concede.
        for f in ["enviar_email", "pagar"] {
            if let Err(msg) = self.exigir(f) {
                relato.push(format!("Ferramenta '{f}': {msg}"));
            }
        }
        Ok(relato)
    }
}

pub fn anexar(arquivo: &Path, v: &Value) -> Result<(), String> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(arquivo)
        .and_then(|mut f| f.write_all(format!("{v}\n").as_bytes()).and_then(|_| f.sync_data()))
        .map_err(|e| format!("não consegui gravar {}: {e}", arquivo.display()))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn servidor_nao_acredita_no_leitor() {
        let regras: Regras = serde_json::from_str(leitor::REGRAS_ATUAIS).unwrap();
        let t = include_str!("../fixtures/sinteticos/01-limpo.txt");
        assert!(conferir_leitura(t, &regras, leitor::extrair(t, &regras)).is_ok());
        let mut falso = leitor::extrair(t, &regras);
        falso.campos[2].valor = "R$ 9.999,00".into();
        assert!(conferir_leitura(t, &regras, falso).is_err());
        let incerto = include_str!("../fixtures/sinteticos/02-incerto.txt");
        let mut falso = leitor::extrair(incerto, &regras);
        falso.campos[2].estado = Estado::Certo;
        assert!(conferir_leitura(incerto, &regras, falso).is_err());
    }
}
