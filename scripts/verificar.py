#!/usr/bin/env python3
"""Verificador independente do log de prova. Não usa nenhum código do produto.

Formato: uma linha JSON {"payload": "<JSON>", "sig": "<hex>"} por registro.
Assinado: b"agente-local-auditavel/log/v1\\n" + payload (UTF-8), Ed25519.
Cada payload traz "seq" (1, 2, ...) e "anterior" = SHA-256 dos bytes assinados
do registro anterior (64 zeros no primeiro).
"""
import argparse
import hashlib
import json
import sys

DOMINIO = b"agente-local-auditavel/log/v1\n"


def falhar(msg):
    print("REPROVADO:", msg)
    sys.exit(1)


def main():
    a = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    a.add_argument("log")
    a.add_argument("--chave", required=True, help="arquivo com a chave pública em hex")
    a.add_argument("--impressao", required=True,
                   help="SHA-256 da chave pública, anotado POR FORA (não venha junto com o log)")
    a.add_argument("--recibo", help="N:hash guardado antes; detecta corte do fim do log")
    a.add_argument("--documento", help="documento a conferir contra o compromisso")
    a.add_argument("--revelacoes", help="revelacoes.jsonl (nonces), usado com --documento")
    a.add_argument("--lancamentos", help="lancamentos.jsonl a conferir contra a cadeia")
    o = a.parse_args()

    try:
        from cryptography.exceptions import InvalidSignature
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
    except ImportError:
        falhar("falta a biblioteca. Rode: sudo apt install -y python3-cryptography")

    bruta = bytes.fromhex(open(o.chave).read().strip())
    if hashlib.sha256(bruta).hexdigest() != o.impressao.lower():
        falhar("a chave pública não é a da impressão digital informada")
    chave = Ed25519PublicKey.from_public_bytes(bruta)

    texto = open(o.log, "rb").read().decode("utf-8")
    if texto and not texto.endswith("\n"):
        falhar("última linha incompleta")
    anterior, hashes, eventos = "0" * 64, [], []
    for n, linha in enumerate(texto.split("\n")[:-1], 1):
        try:
            reg = json.loads(linha)
            assinado = DOMINIO + reg["payload"].encode("utf-8")
            chave.verify(bytes.fromhex(reg["sig"]), assinado)
            ev = json.loads(reg["payload"])
        except InvalidSignature:
            falhar(f"linha {n}: assinatura não confere")
        except (ValueError, KeyError, TypeError):
            falhar(f"linha {n}: formato inválido")
        if ev.get("seq") != n or ev.get("anterior") != anterior:
            falhar(f"linha {n}: cadeia quebrada")
        anterior = hashlib.sha256(assinado).hexdigest()
        hashes.append(anterior)
        eventos.append(ev)

    if not eventos:
        falhar("log vazio não prova nada")

    if o.lancamentos:
        provados = sorted(e.get("lancamento", "") for e in eventos
                          if e.get("tipo") == "resultado" and e.get("resultado") == "efetivado")
        try:
            linhas = open(o.lancamentos, "rb").read().split(b"\n")
        except FileNotFoundError:
            linhas = []
        if sorted(hashlib.sha256(l).hexdigest() for l in linhas if l) != provados:
            falhar("o arquivo de lançamentos não bate com a cadeia")

    if o.recibo:
        num, _, h = o.recibo.partition(":")
        if not num.isdigit() or not 0 < int(num) <= len(hashes) or hashes[int(num) - 1] != h:
            falhar("o recibo não está na cadeia: o log foi cortado ou refeito")

    if o.documento:
        if not o.revelacoes:
            falhar("--documento precisa de --revelacoes")
        conteudo = open(o.documento, "rb").read()
        achados = set()
        for linha in open(o.revelacoes):
            r = json.loads(linha)
            c = hashlib.sha256(b"doc/v1\0" + bytes.fromhex(r["nonce_doc"]) + conteudo).hexdigest()
            achados |= {e["seq"] for e in eventos
                        if e.get("proposta_id") == r["proposta_id"] and e.get("doc") == c}
        if not achados:
            falhar("esse documento não aparece na cadeia")
        print("Documento presente nos registros:", sorted(achados))

    if not o.lancamentos and any(e.get("resultado") == "efetivado" for e in eventos):
        print("AVISO: o arquivo de lançamentos NÃO foi conferido (use --lancamentos).")
    print(f"APROVADO: {len(eventos)} registros, assinaturas e encadeamento conferem.")
    if hashes:
        print(f"Recibo atual (guarde fora desta máquina): {len(hashes)}:{hashes[-1]}")


if __name__ == "__main__":
    main()
