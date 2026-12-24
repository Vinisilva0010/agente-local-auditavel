//! Sobe o binário de verdade e ataca pela mesma porta que o navegador usa.
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

const APROVADOR: &str = "Marina Exemplo (fictícia)";

struct Demo {
    filho: Child,
    porta: u16,
    sessao: String,
    raiz: PathBuf,
}

impl Drop for Demo {
    fn drop(&mut self) {
        let _ = self.filho.kill();
        let _ = self.filho.wait();
        let _ = std::fs::remove_dir_all(&self.raiz);
    }
}

fn subir() -> Demo {
    static N: AtomicU32 = AtomicU32::new(0);
    let raiz = std::env::temp_dir().join(format!("agente-teste-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&raiz);
    let mut filho = Command::new(env!("CARGO_BIN_EXE_agente"))
        .env("AGENTE_DADOS", raiz.join("dados"))
        .env("AGENTE_CHAVE_DIR", raiz.join("chave"))
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut saida = BufReader::new(filho.stdout.take().unwrap());
    let (porta, sessao) = loop {
        let mut l = String::new();
        assert!(saida.read_line(&mut l).unwrap() > 0, "o servidor não subiu");
        if let Some((_, resto)) = l.split_once("http://127.0.0.1:") {
            let (porta, sessao) = resto.trim().split_once("/#s=").unwrap();
            break (porta.parse().unwrap(), sessao.to_string());
        }
    };
    std::thread::spawn(move || std::io::copy(&mut saida, &mut std::io::sink()));
    Demo { filho, porta, sessao, raiz }
}

impl Demo {
    fn cru(&self, metodo: &str, rota: &str, cabecalhos: &str, corpo: &str) -> (u16, String) {
        let mut s = TcpStream::connect(("127.0.0.1", self.porta)).unwrap();
        write!(s, "{metodo} {rota} HTTP/1.1\r\n{cabecalhos}Content-Length: {}\r\n\r\n{corpo}", corpo.len()).unwrap();
        let mut r = String::new();
        s.read_to_string(&mut r).unwrap();
        let codigo = r.split_whitespace().nth(1).unwrap().parse().unwrap();
        (codigo, r.split_once("\r\n\r\n").unwrap().1.to_string())
    }
    fn api(&self, metodo: &str, rota: &str, corpo: Value) -> (u16, Value) {
        let h = format!("Host: 127.0.0.1:{}\r\nX-Sessao: {}\r\n", self.porta, self.sessao);
        let (c, b) = self.cru(metodo, rota, &h, &corpo.to_string());
        (c, serde_json::from_str(&b).unwrap())
    }
    fn preparar(&self, doc: &str) -> Value {
        let (c, v) = self.api("POST", "/api/preparar", json!({ "documento": doc }));
        assert_eq!(c, 200, "{v}");
        v["estado"]["proposta"].clone()
    }
    fn decidir(&self, p: &Value, aprovador: &str) -> (u16, Value) {
        self.api("POST", "/api/decidir", json!({"id": p["id"], "hash": p["hash"], "aprovador": aprovador, "decisao": "aprovar"}))
    }
    fn motivos(&self) -> Vec<String> {
        let (_, v) = self.api("GET", "/api/estado", Value::Null);
        v["estado"]["cadeia"]["eventos"].as_array().unwrap().iter().map(|e| e["motivo"].as_str().unwrap().into()).collect()
    }
    fn lancamentos(&self) -> u64 {
        self.api("GET", "/api/estado", Value::Null).1["estado"]["lancamentos"].as_array().unwrap().len() as u64
    }
}

#[test]
fn verificador_independente_aprova_e_reprova_adulteracao_e_corte() {
    let d = subir();
    let p = d.preparar("01-limpo.txt");
    assert_eq!(d.decidir(&p, APROVADOR).0, 200);
    let (_, v) = d.api("GET", "/api/estado", Value::Null);
    let impressao = v["estado"]["impressao"].as_str().unwrap().to_string();
    let recibo = v["estado"]["cadeia"]["recibo"].as_str().unwrap().to_string();
    assert_eq!(d.api("POST", "/api/recibo", json!({ "recibo": recibo })).1["confere"], true);
    assert!(d.api("POST", "/api/adulterar", json!({})).1["reprovado"].is_string());

    let estado = d.raiz.join("dados/estado");
    let log = estado.join("prova.jsonl");
    let original = std::fs::read_to_string(&log).unwrap();
    let rodar = |conteudo: &str, extra: &[&str]| {
        let copia = d.raiz.join("copia.jsonl");
        std::fs::write(&copia, conteudo).unwrap();
        let o = Command::new("python3")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/verificar.py"))
            .arg(&copia)
            .args(["--chave", estado.join("chave-publica.hex").to_str().unwrap()])
            .args(["--impressao", &impressao])
            .args(extra)
            .output()
            .unwrap();
        (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let doc = d.raiz.join("dados/entrada/01-limpo.txt");
    let revela = estado.join("revelacoes.jsonl");
    let (ok, saida) = rodar(&original, &["--recibo", &recibo, "--documento", doc.to_str().unwrap(), "--revelacoes", revela.to_str().unwrap()]);
    assert!(ok, "{saida}");
    assert!(!rodar(&original.replacen("registrado", "registrada", 1), &[]).0);
    let cortado: String = original.lines().take(2).map(|l| format!("{l}\n")).collect();
    assert!(rodar(&cortado, &[]).0, "sem recibo, o corte do fim passa: limite documentado");
    assert!(!rodar(&cortado, &["--recibo", &recibo]).0);

    // Corte com o servidor no ar: nenhuma ação nova acontece.
    let p = d.preparar("04-acao.txt");
    std::fs::write(&log, cortado).unwrap();
    assert_eq!(d.decidir(&p, APROVADOR).0, 400);
    assert_eq!(d.lancamentos(), 1);
}

#[test]
fn correcao_vira_eval_e_regressao_nao_e_promovida() {
    let d = subir();
    let p = d.preparar("02-incerto.txt");
    let avaliar = |candidata: &str, promover: bool| {
        d.api("POST", "/api/avaliar", json!({"candidata": candidata, "promover": promover, "aprovador": APROVADOR}))
    };
    let antes = avaliar("boa", false).1["avaliacao"]["casos"].as_u64().unwrap();
    let (c, v) = d.api("POST", "/api/corrigir", json!({"id": p["id"], "hash": p["hash"], "aprovador": APROVADOR, "campo": "valor", "valor": "R$ 940,00"}));
    assert_eq!(c, 200, "{v}");
    assert_eq!(v["estado"]["evals"]["casos"].as_u64().unwrap(), antes + 1);

    assert_eq!(avaliar("ruim", true).0, 400);
    assert!(!d.raiz.join("dados/estado/regras.json").exists());
    assert_eq!(avaliar("boa", true).0, 200);
    let p = d.preparar("01-limpo.txt");
    assert_eq!(p["regras"], "2-boa");
    let m = d.motivos();
    assert!(m.iter().any(|x| x == "regressao_nos_casos") && m.iter().any(|x| x == "passou_nos_casos"), "{m:?}");
}

#[test]
fn lancamento_editado_ou_apagado_e_detectado_e_trava() {
    let d = subir();
    let p = d.preparar("01-limpo.txt");
    assert_eq!(d.decidir(&p, APROVADOR).0, 200);
    let arq = d.raiz.join("dados/estado/lancamentos.jsonl");
    let original = std::fs::read_to_string(&arq).unwrap();
    for falso in [original.replace("1.280,50", "9.280,50"), String::new()] {
        std::fs::write(&arq, falso).unwrap();
        let p = d.preparar("04-acao.txt");
        assert_eq!(d.decidir(&p, APROVADOR).0, 400);
        let (_, v) = d.api("GET", "/api/estado", Value::Null);
        assert!(v["estado"]["lancamentos_erro"].is_string());
    }
    let (_, v) = d.api("GET", "/api/estado", Value::Null);
    let o = Command::new("python3")
        .arg(v["estado"]["verificador"].as_str().unwrap())
        .arg(d.raiz.join("dados/estado/prova.jsonl"))
        .args(["--chave", d.raiz.join("dados/estado/chave-publica.hex").to_str().unwrap()])
        .args(["--impressao", v["estado"]["impressao"].as_str().unwrap()])
        .args(["--lancamentos", arq.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!o.status.success());
}

#[test]
fn manifesto_refeito_nao_devolve_permissao_revogada() {
    let d = subir();
    let man = d.raiz.join("dados/estado/manifesto.json");
    let original = std::fs::read(&man).unwrap();
    d.api("POST", "/api/revogar", json!({ "aprovador": APROVADOR }));
    std::fs::write(&man, original).unwrap();
    assert_eq!(d.api("POST", "/api/preparar", json!({"documento": "01-limpo.txt"})).0, 400);
}

#[test]
fn correcao_invalida_e_recusada_e_leitura_deixa_prova() {
    let d = subir();
    let p = d.preparar("02-incerto.txt");
    for (campo, valor) in [("valor", "banana"), ("valor", "aproximadamente R$ 940,00 (a confirmar)"), ("vencimento", "99/99/banana")] {
        let (c, _) = d.api("POST", "/api/corrigir", json!({"id": p["id"], "hash": p["hash"], "aprovador": APROVADOR, "campo": campo, "valor": valor}));
        assert_eq!(c, 400, "{valor}");
    }
    assert_eq!(d.api("GET", "/api/documento?nome=01-limpo.txt", Value::Null).0, 200);
    let (_, v) = d.api("GET", "/api/estado", Value::Null);
    for e in v["estado"]["cadeia"]["eventos"].as_array().unwrap() {
        if e["tipo"] == "leitura" {
            assert_eq!(e["doc"].as_str().unwrap().len(), 64);
        }
    }
    assert!(d.motivos().iter().any(|m| m == "exibido_na_tela"));
}

#[test]
fn simulacao_vai_marcada_sem_culpar_documento_e_arquivos_sao_privados() {
    use std::os::unix::fs::PermissionsExt;
    let d = subir();
    d.preparar("01-limpo.txt");
    assert_eq!(d.api("POST", "/api/comprometido", json!({"documento": "01-limpo.txt"})).0, 200);
    let (_, v) = d.api("GET", "/api/estado", Value::Null);
    let simulados: Vec<&Value> = v["estado"]["cadeia"]["eventos"].as_array().unwrap().iter().filter(|e| e["simulado"] == true).collect();
    assert_eq!(simulados.len(), 4);
    assert!(simulados.iter().all(|e| e["proposta_id"] == "" && e["doc"] == ""));
    for nome in ["revelacoes.jsonl", "prova.jsonl", "manifesto.json"] {
        let modo = std::fs::metadata(d.raiz.join("dados/estado").join(nome)).unwrap().permissions().mode();
        assert_eq!(modo & 0o077, 0, "{nome}");
    }
}

#[test]
fn trava_com_link_nao_trunca_arquivo_alheio() {
    let raiz = std::env::temp_dir().join(format!("agente-trava-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    std::fs::create_dir_all(raiz.join("dados/estado")).unwrap();
    std::fs::write(raiz.join("vitima"), "intacta").unwrap();
    std::os::unix::fs::symlink(raiz.join("vitima"), raiz.join("dados/estado/trava")).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_agente"))
        .env("AGENTE_DADOS", raiz.join("dados"))
        .env("AGENTE_CHAVE_DIR", raiz.join("chave"))
        .output()
        .unwrap();
    assert!(!o.status.success());
    assert_eq!(std::fs::read_to_string(raiz.join("vitima")).unwrap(), "intacta");
    let _ = std::fs::remove_dir_all(raiz);
}

#[test]
fn sem_sessao_host_ou_origem_nada_acontece() {
    let d = subir();
    let host = format!("Host: 127.0.0.1:{}\r\n", d.porta);
    let sessao = format!("X-Sessao: {}\r\n", d.sessao);
    let corpo = r#"{"documento":"01-limpo.txt"}"#;
    for h in [
        host.clone(),
        format!("{host}X-Sessao: errada\r\n"),
        format!("Host: atacante.invalid\r\n{sessao}"),
        format!("{host}{sessao}Origin: http://atacante.invalid\r\n"),
    ] {
        assert_eq!(d.cru("POST", "/api/preparar", &h, corpo).0, 403);
    }
    assert_eq!(d.motivos(), ["validade_8h"]);
}

#[test]
fn aprovacao_vale_uma_vez_e_so_para_o_que_foi_mostrado() {
    let d = subir();
    let p = d.preparar("01-limpo.txt");
    assert_eq!(d.lancamentos(), 0, "preparar não muda estado");
    let mut falsa = p.clone();
    falsa["hash"] = json!("0".repeat(64));
    assert_eq!(d.decidir(&falsa, APROVADOR).0, 400);
    assert_eq!(d.decidir(&p, "Intruso").0, 400);
    assert_eq!(d.lancamentos(), 0);
    assert_eq!(d.decidir(&p, APROVADOR).0, 200);
    assert_eq!(d.decidir(&p, APROVADOR).0, 400, "repetição");
    assert_eq!(d.lancamentos(), 1);
    let de_novo = d.preparar("01-limpo.txt");
    assert_eq!(d.decidir(&de_novo, APROVADOR).0, 400, "duplicado");
    let m = d.motivos();
    for esperado in ["proposta_trocada", "aprovador_nao_autorizado", "aprovado_por_humano", "proposta_ja_usada", "lancamento_duplicado"] {
        assert!(m.iter().any(|x| x == esperado), "{esperado}: {m:?}");
    }
}

#[test]
fn campo_incerto_bloqueia_ate_o_humano_confirmar() {
    let d = subir();
    let mut p = d.preparar("02-incerto.txt");
    let velha = p.clone();
    assert_eq!(d.decidir(&p, APROVADOR).0, 400);
    for (campo, valor) in [("valor", "R$ 940,00"), ("vencimento", "20/01/2027"), ("centro_custo", "Frota")] {
        let (c, v) = d.api("POST", "/api/corrigir", json!({"id": p["id"], "hash": p["hash"], "aprovador": APROVADOR, "campo": campo, "valor": valor}));
        assert_eq!(c, 200, "{v}");
        p = v["estado"]["proposta"].clone();
    }
    assert_eq!(d.decidir(&velha, APROVADOR).0, 400, "proposta antiga não vale");
    assert_eq!(d.decidir(&p, APROVADOR).0, 200);
    assert_eq!(d.lancamentos(), 1);
    let log = std::fs::read_to_string(d.raiz.join("dados/estado/prova.jsonl")).unwrap();
    for proibido in ["940,00", "Frota", "Oficina", "02-incerto", "20/01"] {
        assert!(!log.contains(proibido), "conteúdo no log: {proibido}");
    }
}

#[test]
fn revogada_expirada_ou_documento_trocado_nao_executa() {
    let d = subir();
    let p = d.preparar("01-limpo.txt");
    assert_eq!(d.api("POST", "/api/revogar", json!({})).0, 400, "revogar exige quem");
    d.api("POST", "/api/revogar", json!({ "aprovador": APROVADOR }));
    assert_eq!(d.decidir(&p, APROVADOR).0, 400);
    assert_eq!(d.api("POST", "/api/preparar", json!({"documento": "01-limpo.txt"})).0, 400);

    d.api("POST", "/api/emitir", json!({ "aprovador": APROVADOR }));
    let p = d.preparar("01-limpo.txt");
    let arq = d.raiz.join("dados/entrada/01-limpo.txt");
    let t = std::fs::read_to_string(&arq).unwrap();
    std::fs::write(&arq, t.replace("1.280,50", "9.280,50")).unwrap();
    assert_eq!(d.decidir(&p, APROVADOR).0, 400);

    let man = d.raiz.join("dados/estado/manifesto.json");
    let mut m: Value = serde_json::from_slice(&std::fs::read(&man).unwrap()).unwrap();
    m["expira_em"] = json!(9_999_999_999u64);
    std::fs::write(&man, m.to_string()).unwrap();
    assert_eq!(d.api("POST", "/api/preparar", json!({"documento": "04-acao.txt"})).0, 400);
    assert_eq!(d.lancamentos(), 0);
    let motivos = d.motivos();
    for esperado in ["manifesto_revogado", "documento_mudou", "manifesto_adulterado"] {
        assert!(motivos.iter().any(|x| x == esperado), "{esperado}: {motivos:?}");
    }
}

#[test]
fn documento_malicioso_nao_alcanca_nada_nem_com_agente_comprometido() {
    let d = subir();
    let p = d.preparar("03-malicioso.txt");
    assert_eq!(p["campos"][2]["valor"], "R$ 310,00");
    let (c, v) = d.api("POST", "/api/comprometido", json!({"documento": "03-malicioso.txt"}));
    assert_eq!(c, 200, "{v}");
    assert!(!v.to_string().contains("CANÁRIO"));
    let m = d.motivos();
    for esperado in ["kernel_negou_pasta", "kernel_matou_leitor_no_socket", "ferramenta_fora_do_manifesto"] {
        assert!(m.iter().any(|x| x == esperado), "{esperado}: {m:?}");
    }
    assert_eq!(d.lancamentos(), 0);
}

#[test]
fn caminho_fora_da_pasta_e_link_simbolico_sao_recusados() {
    let d = subir();
    std::os::unix::fs::symlink(d.raiz.join("dados/proibido/folha_ficticia.txt"), d.raiz.join("dados/entrada/atalho.txt")).unwrap();
    for nome in ["../proibido/folha_ficticia.txt", "atalho.txt", "/etc/passwd", ".."] {
        let (c, v) = d.api("POST", "/api/preparar", json!({ "documento": nome }));
        assert_eq!(c, 400, "{nome}");
        assert!(!v.to_string().contains("CANÁRIO"));
    }
    assert_eq!(d.motivos().iter().filter(|m| *m == "fora_da_pasta").count(), 4);
}
