//! Log de prova: linhas assinadas (Ed25519) e encadeadas por SHA-256.
//! Cada linha: {"payload":"<JSON exato>","sig":"<hex>"}. Assina-se DOMINIO + bytes do payload.
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const DOMINIO: &[u8] = b"agente-local-auditavel/log/v1\n";

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
pub fn de_hex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}
pub fn sha(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}
pub fn aleatorio<const N: usize>() -> Result<[u8; N], String> {
    let mut b = [0u8; N];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .map_err(|e| format!("sem /dev/urandom: {e}"))?;
    Ok(b)
}
/// Compromisso: sem o nonce, não dá para adivinhar o conteúdo por força bruta.
pub fn compromisso(dominio: &str, nonce: &[u8], conteudo: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(dominio.as_bytes());
    h.update([0]);
    h.update(nonce);
    h.update(conteudo);
    hex(&h.finalize())
}

/// Impressão digital da chave pública, para conferir por fora do log.
pub fn impressao(v: &VerifyingKey) -> String {
    sha(v.as_bytes())
}

/// Carrega a chave local ou cria uma nova (0600) fora do repositório.
pub fn carregar_chave(pasta: &Path) -> Result<SigningKey, String> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let arq = pasta.join("chave-ed25519");
    let erro = |e: std::io::Error| format!("chave local em {}: {e}", arq.display());
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(pasta)
        .map_err(erro)?;
    if !arq.exists() {
        let semente: [u8; 32] = aleatorio()?;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&arq)
            .and_then(|mut f| f.write_all(&semente))
            .map_err(erro)?;
    }
    let bytes = std::fs::read(&arq).map_err(erro)?;
    let semente: [u8; 32] = bytes
        .try_into()
        .map_err(|_| format!("chave inválida em {}; mova o arquivo e rode de novo", arq.display()))?;
    Ok(SigningKey::from_bytes(&semente))
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Evento {
    pub v: u8,
    pub seq: u64,
    pub hora: u64,
    pub tipo: String,
    pub ferramenta: String,
    /// "permitido", "negado" ou "registrado"
    pub decisao: String,
    pub motivo: String,
    /// "servidor" (observado) ou "leitor" (relatado pelo processo isolado)
    pub origem: String,
    pub aprovador: String,
    pub proposta_id: String,
    pub doc: String,
    pub proposta: String,
    pub manifesto: String,
    pub resultado: String,
    /// SHA-256 da linha exata gravada em lancamentos.jsonl (ela leva um nonce).
    #[serde(default)]
    pub lancamento: String,
    /// Gerado pelo botão de demonstração, não por um ataque real.
    #[serde(default)]
    pub simulado: bool,
    pub anterior: String,
}

#[derive(Serialize, Deserialize)]
struct Linha {
    payload: String,
    sig: String,
}

pub struct Verificado {
    pub eventos: Vec<Evento>,
    pub hashes: Vec<String>,
}

pub fn verificar(texto: &str, chave: &VerifyingKey) -> Result<Verificado, String> {
    let mut v = Verificado { eventos: Vec::new(), hashes: Vec::new() };
    let mut anterior = "0".repeat(64);
    if !texto.is_empty() && !texto.ends_with('\n') {
        return Err("última linha incompleta".into());
    }
    for (i, l) in texto.lines().enumerate() {
        let n = i + 1;
        let linha: Linha = serde_json::from_str(l).map_err(|_| format!("linha {n}: formato inválido"))?;
        let assinado = [DOMINIO, linha.payload.as_bytes()].concat();
        let sig = de_hex(&linha.sig)
            .and_then(|b| Signature::from_slice(&b).ok())
            .ok_or(format!("linha {n}: assinatura ilegível"))?;
        chave
            .verify(&assinado, &sig)
            .map_err(|_| format!("linha {n}: assinatura não confere"))?;
        let e: Evento = serde_json::from_str(&linha.payload).map_err(|_| format!("linha {n}: evento inválido"))?;
        if e.seq != n as u64 || e.anterior != anterior {
            return Err(format!("linha {n}: cadeia quebrada"));
        }
        anterior = sha(&assinado);
        v.hashes.push(anterior.clone());
        v.eventos.push(e);
    }
    Ok(v)
}

pub struct Log {
    pub arquivo: PathBuf,
    chave: SigningKey,
    pub publica: VerifyingKey,
    /// Cabeça que este processo conhece: corte do log durante a execução é detectado.
    total: u64,
    ultimo: String,
    falhou: bool,
}

impl Log {
    pub fn abrir(arquivo: PathBuf, chave: SigningKey) -> Result<Self, String> {
        let publica = chave.verifying_key();
        let mut log = Log { arquivo, chave, publica, total: 0, ultimo: "0".repeat(64), falhou: false };
        match log.ler() {
            Ok(v) => {
                log.total = v.eventos.len() as u64;
                log.ultimo = v.hashes.last().cloned().unwrap_or(log.ultimo);
            }
            Err(_) => log.falhou = true,
        }
        Ok(log)
    }


    fn ler(&self) -> Result<Verificado, String> {
        match std::fs::read_to_string(&self.arquivo) {
            Ok(t) => verificar(&t, &self.publica),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => verificar("", &self.publica),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Verifica o arquivo inteiro e compara com a cabeça conhecida.
    pub fn conferir(&self) -> Result<Verificado, String> {
        let v = self.ler()?;
        let ultimo = v.hashes.last().cloned().unwrap_or("0".repeat(64));
        if self.falhou || v.eventos.len() as u64 != self.total || ultimo != self.ultimo {
            return Err("o log foi cortado ou alterado".into());
        }
        Ok(v)
    }

    /// Grava e sincroniza. Se não der para provar, quem chamou não pode agir.
    pub fn registrar(&mut self, mut e: Evento) -> Result<(), String> {
        self.conferir().map_err(|m| format!("log de prova inválido ({m}); nada será feito. Guarde a pasta .data como evidência; ./scripts/dev.sh --reset arquiva e recomeça"))?;
        e.v = 1;
        e.seq = self.total + 1;
        e.hora = crate::portao::agora();
        e.anterior = self.ultimo.clone();
        let payload = serde_json::to_string(&e).map_err(|x| x.to_string())?;
        let assinado = [DOMINIO, payload.as_bytes()].concat();
        let sig = hex(&self.chave.sign(&assinado).to_bytes());
        let mut linha = serde_json::to_string(&Linha { payload, sig }).map_err(|x| x.to_string())?;
        linha.push('\n');
        let gravou = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.arquivo)
            .and_then(|mut f| f.write_all(linha.as_bytes()).and_then(|_| f.sync_data()));
        if let Err(x) = gravou {
            self.falhou = true;
            return Err(format!("não consegui gravar a prova: {x}"));
        }
        self.total = e.seq;
        self.ultimo = sha(&assinado);
        Ok(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn exemplo() -> (String, VerifyingKey) {
        let dir = std::env::temp_dir().join(format!("prova-{}", hex(&aleatorio::<8>().unwrap())));
        std::fs::create_dir_all(&dir).unwrap();
        let mut log = Log::abrir(dir.join("log.jsonl"), SigningKey::from_bytes(&[7; 32])).unwrap();
        for t in ["a", "b", "c"] {
            log.registrar(Evento { tipo: t.into(), ..Default::default() }).unwrap();
        }
        let r = (std::fs::read_to_string(&log.arquivo).unwrap(), log.publica);
        // Corte do fim durante a execução é detectado.
        let cortado: String = r.0.lines().take(2).map(|l| format!("{l}\n")).collect();
        std::fs::write(&log.arquivo, cortado).unwrap();
        assert!(log.conferir().is_err());
        assert!(log.registrar(Evento::default()).is_err());
        std::fs::remove_dir_all(dir).unwrap();
        r
    }

    #[test]
    fn le_registro_de_versao_sem_os_campos_novos() {
        let antigo = r#"{"v":1,"seq":1,"hora":0,"tipo":"a","ferramenta":"","decisao":"","motivo":"","origem":"","aprovador":"","proposta_id":"","doc":"","proposta":"","manifesto":"","resultado":"","anterior":""}"#;
        assert!(serde_json::from_str::<Evento>(antigo).is_ok());
    }

    #[test]
    fn detecta_edicao_reordem_remocao_e_chave_trocada() {
        let (t, k) = exemplo();
        assert_eq!(verificar(&t, &k).unwrap().eventos.len(), 3);
        let l: Vec<&str> = t.lines().collect();
        let junta = |v: &[&str]| v.iter().map(|x| format!("{x}\n")).collect::<String>();
        assert!(verificar(&t.replacen(r#"\"tipo\":\"b\""#, r#"\"tipo\":\"x\""#, 1), &k).is_err());
        assert!(verificar(&junta(&[l[0], l[2], l[1]]), &k).is_err());
        assert!(verificar(&junta(&[l[0], l[2]]), &k).is_err());
        let outra = SigningKey::from_bytes(&[8; 32]).verifying_key();
        assert!(verificar(&t, &outra).is_err());
    }
}
