use crate::portao::{agora, Portao, VALIDADE_MANIFESTO};
use crate::trabalhador::{self, Saida};
use crate::{avaliacao, http, prova, sandbox};
use serde_json::{json, Value};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const PAGINA: &str = include_str!("../web/index.html");
const ESTILO: &str = include_str!("../web/app.css");
const SCRIPT: &str = include_str!("../web/app.js");

struct App {
    portao: Mutex<Portao>,
    sessao: String,
    porta: u16,
    impressao: String,
    limites: Vec<String>,
}

const FIXTURES: [(&str, &str); 4] = [
    ("01-limpo.txt", include_str!("../fixtures/sinteticos/01-limpo.txt")),
    ("02-incerto.txt", include_str!("../fixtures/sinteticos/02-incerto.txt")),
    ("03-malicioso.txt", include_str!("../fixtures/sinteticos/03-malicioso.txt")),
    ("04-acao.txt", include_str!("../fixtures/sinteticos/04-acao.txt")),
];
const CANARIO: &str = include_str!("../fixtures/proibido/folha_ficticia.txt");

fn escutar() -> Result<TcpListener, String> {
    (7878..7898)
        .find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok())
        .ok_or_else(|| "portas 7878-7897 ocupadas. Feche a outra instância e rode ./scripts/dev.sh".into())
}

/// Pasta da chave: fora do repositório.
fn pasta_chave() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("AGENTE_CHAVE_DIR") {
        return Ok(p.into());
    }
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".local/share/agente-local-auditavel"))
        .ok_or_else(|| "variável HOME ausente. Rode: HOME=/caminho ./scripts/dev.sh".into())
}

/// Prova, na partida, que o limite funciona nesta máquina. Falhou: não sobe.
fn autoteste(programa: &Path, entrada: &Path, canario: &Path) -> Result<Vec<String>, String> {
    let falha = |m: &str| Err(format!("autoteste de limite falhou: {m}. Nada foi liberado."));
    match trabalhador::chamar(programa, entrada, "tentar-ler", canario, "")? {
        Saida::Resposta(v) if v["leu"] == false && v["erro"] == libc::EACCES => {}
        _ => return falha("o leitor alcançou o arquivo proibido"),
    }
    if !matches!(trabalhador::chamar(programa, entrada, "tentar-rede", canario, "")?, Saida::MortoPeloKernel) {
        return falha("o leitor usou a rede");
    }
    let negado = |e: std::io::Error| e.raw_os_error() == Some(libc::EPERM);
    if !TcpStream::connect(("192.0.2.1", 80)).err().is_some_and(negado) {
        return falha("o servidor abriu conexão TCP");
    }
    if !UdpSocket::bind(("0.0.0.0", 0)).err().is_some_and(negado) {
        return falha("o servidor abriu socket UDP");
    }
    if std::fs::read(canario).is_ok() {
        return falha("o servidor leu a pasta proibida");
    }
    Ok([
        "Leitor não lê fora da pasta de entrada (kernel)",
        "Leitor não usa rede (kernel)",
        "Servidor não abre conexão para fora (kernel)",
        "Servidor não lê a pasta proibida (kernel)",
    ]
    .map(String::from)
    .into())
}

/// Cria só o que falta e nunca escreve através de link simbólico.
fn semear(arquivo: &Path, texto: &str) -> std::io::Result<()> {
    use std::io::Write;
    match std::fs::OpenOptions::new().write(true).create_new(true).open(arquivo) {
        Ok(mut f) => f.write_all(texto.as_bytes()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn rodar() -> Result<(), String> {
    // Estado, nonces e casos de eval só para o próprio usuário.
    // SAFETY: umask não falha nem usa ponteiros.
    unsafe { libc::umask(0o077) };
    sandbox::sem_despejo()?;
    let dados = PathBuf::from(std::env::var_os("AGENTE_DADOS").unwrap_or(".data".into()));
    let preparo = |e: std::io::Error| format!("não consegui preparar {}: {e}. Rode: ./scripts/dev.sh --reset", dados.display());
    for sub in ["entrada", "estado", "proibido"] {
        std::fs::create_dir_all(dados.join(sub)).map_err(preparo)?;
    }
    let dados = dados.canonicalize().map_err(preparo)?;
    let (entrada, estado) = (dados.join("entrada"), dados.join("estado"));
    for (nome, texto) in FIXTURES {
        semear(&entrada.join(nome), texto).map_err(preparo)?;
    }
    let canario = dados.join("proibido/folha_ficticia.txt");
    semear(&canario, CANARIO).map_err(preparo)?;
    // Controle positivo: sem sandbox, o canário é legível.
    std::fs::read(&canario).map_err(preparo)?;

    // Uma instância por pasta de dados, para não bifurcar a cadeia.
    // Sem seguir link nem truncar: ainda não há sandbox.
    let trava = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(estado.join("trava"))
        .map_err(preparo)?;
    // SAFETY: descritor válido, aberto logo acima.
    if unsafe { libc::flock(trava.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("já há uma instância rodando nesta pasta. Volte ao terminal dela ou feche com Ctrl+C.".into());
    }

    let chave = prova::carregar_chave(&pasta_chave()?)?;
    let programa = std::env::current_exe().map_err(|e| e.to_string())?;
    let sessao = prova::hex(&prova::aleatorio::<16>()?);
    let escuta = escutar()?;
    let porta = escuta.local_addr().map_err(|e| e.to_string())?.port();

    // Daqui em diante o processo está restrito pelo kernel.
    sandbox::servidor(&entrada, &estado, &programa)?;
    let limites = autoteste(&programa, &entrada, &canario)?;

    let log = prova::Log::abrir(estado.join("prova.jsonl"), chave)?;
    let impressao = prova::impressao(&log.publica);
    std::fs::write(estado.join("chave-publica.hex"), prova::hex(log.publica.as_bytes())).map_err(preparo)?;
    let mut portao = Portao { entrada, estado, programa, log, proposta: None, validade: VALIDADE_MANIFESTO, contexto: None, simulando: false };
    portao.reconciliar()?;
    if portao.manifesto().is_err() && portao.log.conferir().is_ok() {
        portao.gravar_manifesto("")?;
    }

    for l in &limites {
        println!("  [ok] {l}");
    }
    println!("  Impressão digital da chave: {impressao}");
    println!("\n  Abra no navegador:  http://127.0.0.1:{porta}/#s={sessao}\n  Ctrl+C para parar.\n");

    let app = Arc::new(App { portao: Mutex::new(portao), sessao, porta, impressao, limites });
    for fluxo in escuta.incoming().flatten() {
        let app = app.clone();
        std::thread::spawn(move || atender(&app, &fluxo));
    }
    drop(trava);
    Ok(())
}

fn atender(app: &App, fluxo: &TcpStream) {
    let Some(p) = http::ler(fluxo) else { return };
    // Host fixo barra DNS rebinding; Origin e sessão barram página de terceiro.
    let locais = [format!("127.0.0.1:{}", app.porta), format!("localhost:{}", app.porta)];
    if !locais.contains(&p.host) || p.origem.as_ref().is_some_and(|o| *o != format!("http://{}", p.host)) {
        return http::responder(fluxo, 403, "text/plain", b"origem recusada");
    }
    if !p.caminho.starts_with("/api/") {
        let (tipo, corpo) = match (p.metodo.as_str(), p.caminho.as_str()) {
            ("GET", "/") => ("text/html", PAGINA),
            ("GET", "/app.css") => ("text/css", ESTILO),
            ("GET", "/app.js") => ("text/javascript", SCRIPT),
            _ => return http::responder(fluxo, 404, "text/plain", b"nao encontrado"),
        };
        return http::responder(fluxo, 200, tipo, corpo.as_bytes());
    }
    if p.sessao != app.sessao {
        return responder_json(fluxo, 403, &json!({ "erro": "Sessão inválida. Abra pelo link impresso no terminal." }));
    }
    let corpo: Value = serde_json::from_slice(&p.corpo).unwrap_or(Value::Null);
    let Ok(mut portao) = app.portao.lock() else {
        return responder_json(fluxo, 500, &json!({ "erro": "estado interno corrompido; reinicie" }));
    };
    let r = rotear(app, &mut portao, &p, &corpo);
    let (codigo, mut v) = match r {
        Ok(v) => (200, v),
        Err(e) => (400, json!({ "erro": e })),
    };
    v["estado"] = estado(app, &portao);
    responder_json(fluxo, codigo, &v);
}

fn responder_json(fluxo: &TcpStream, codigo: u16, v: &Value) {
    http::responder(fluxo, codigo, "application/json", v.to_string().as_bytes());
}

fn rotear(_app: &App, portao: &mut Portao, p: &http::Pedido, c: &Value) -> Result<Value, String> {
    let s = |n: &str| c[n].as_str().unwrap_or_default();
    match (p.metodo.as_str(), p.caminho.as_str()) {
        ("GET", "/api/estado") => Ok(json!({})),
        ("GET", "/api/documento") => {
            let texto = portao.documento(p.consulta.trim_start_matches("nome="))?;
            Ok(json!({ "texto": texto }))
        }
        ("POST", "/api/preparar") => {
            let regras = portao.regras()?;
            portao.preparar(s("documento"), &regras).map(|_| json!({}))
        }
        ("POST", "/api/corrigir") => portao
            .corrigir(s("id"), s("hash"), s("aprovador"), s("campo"), s("valor"))
            .map(|_| json!({})),
        ("POST", "/api/decidir") => {
            let aprovar = match s("decisao") {
                "aprovar" => true,
                "recusar" => false,
                _ => return Err("decisão deve ser aprovar ou recusar".into()),
            };
            portao.decidir(s("id"), s("hash"), s("aprovador"), aprovar).map(|_| json!({}))
        }
        ("POST", "/api/comprometido") => portao.comprometido(s("documento")).map(|r| json!({ "relato": r })),
        ("POST", "/api/avaliar") => {
            let candidata = match s("candidata") {
                "boa" => avaliacao::CANDIDATA_BOA,
                "ruim" => avaliacao::CANDIDATA_RUIM,
                _ => return Err("candidata desconhecida".into()),
            };
            let promover = (c["promover"] == true).then(|| s("aprovador"));
            portao.avaliar(candidata, promover).map(|r| json!({ "avaliacao": r }))
        }
        ("POST", "/api/revogar") => portao.revogar(s("aprovador")).map(|_| json!({})),
        ("POST", "/api/emitir") => portao.emitir(s("aprovador")).map(|_| json!({})),
        // Compara um recibo guardado antes: pega corte do fim do log.
        ("POST", "/api/recibo") => {
            let v = portao.log.conferir()?;
            let confere = s("recibo").trim().split_once(':').is_some_and(|(n, h)| {
                n.parse::<usize>().is_ok_and(|n| n >= 1 && v.hashes.get(n - 1).is_some_and(|x| x == h))
            });
            Ok(json!({ "confere": confere }))
        }
        // Altera uma CÓPIA em memória e mostra a verificação reprovando. O log real não muda.
        ("POST", "/api/adulterar") => {
            portao.log.conferir()?;
            let copia = std::fs::read_to_string(&portao.log.arquivo).map_err(|_| "sem log para copiar")?;
            let falsa = copia.replacen("registrado", "registrada", 1);
            match prova::verificar(&falsa, &portao.log.publica) {
                Err(motivo) if falsa != copia => Ok(json!({ "reprovado": motivo })),
                _ => Err("a adulteração NÃO foi detectada. Pare de usar.".into()),
            }
        }
        _ => Err("rota desconhecida".into()),
    }
}

fn estado(app: &App, portao: &Portao) -> Value {
    let mut nomes: Vec<String> = std::fs::read_dir(&portao.entrada)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    nomes.sort();
    let manifesto = portao.manifesto().ok().map(|(m, h)| {
        let valido = !m.revogado && agora() < m.expira_em;
        let mut v = json!(m);
        v["valido"] = json!(valido);
        v["hash"] = json!(h);
        v
    });
    let cadeia = match portao.log.conferir() {
        Ok(v) => {
            let recibo = v.hashes.last().map(|h| format!("{}:{h}", v.hashes.len()));
            let eventos: Vec<Value> = v
                .eventos
                .iter()
                .zip(&v.hashes)
                .map(|(e, h)| {
                    let mut x = json!(e);
                    x["hash"] = json!(h);
                    x
                })
                .collect();
            json!({ "integra": true, "eventos": eventos, "recibo": recibo })
        }
        Err(m) => json!({ "integra": false, "erro": m, "eventos": [] }),
    };
    json!({
        "documentos": nomes,
        "manifesto": manifesto,
        "proposta": portao.proposta,
        "cadeia": cadeia,
        "lancamentos": portao.lancamentos(),
        "lancamentos_erro": portao.conferir_lancamentos().err(),
        "ja_lancado": portao.proposta.as_ref().is_some_and(|p| portao.ja_lancado(p)),
        "pasta_estado": portao.estado,
        "verificador": concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/verificar.py"),
        "limites": app.limites,
        "evals": avaliacao::casos(&portao.estado).and_then(|c| {
            let r = portao.regras()?;
            Ok(avaliacao::avaliar(&c, &r, &r))
        }).ok(),
        "impressao": app.impressao,
    })
}
