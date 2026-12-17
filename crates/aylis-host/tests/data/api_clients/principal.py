"""A conversa inteira com as duas APIs pelo cliente gerado (tests/api_clients.rs)."""

import datetime
import os

from aylis_client import ApiFault, ApiUpload
from clients import anexos as rotas
from clients.anexos import Anexos
from clients.loja import Loja, PedidosItem, PedidosPedido

from .components import EventStreamClient, Form, WebSocketClient, frmPrincipal  # noqa: E402

DIR = os.environ["TEST_DIR"]
BIG = "olá".encode() * 500_000
state = {"id": "", "sent": False, "deleted": False, "gone": False}


def must(ok, what):
    if not ok:
        raise Exception(what)


def finish(aylis, text):
    with open(os.path.join(DIR, "out.txt"), "w", encoding="utf-8") as f:
        f.write(text)
    aylis.send("close")


def guarded(body):
    def run(aylis, *args):
        try:
            body(aylis, *args)
        except Exception as e:
            finish(aylis, f"{body.__name__}: {type(e).__name__}: {e}")

    run.__name__ = body.__name__
    return run


def check_end(aylis):
    if state["sent"] and state["deleted"] and state["gone"]:
        finish(aylis, "ok")


def check_loja():
    loja = Loja(frmPrincipal.httpLoja)
    loja.sign_in_with_key("chave")
    pedido = PedidosPedido(id=9007199254740993, class_="ação \"1\"", itens=[PedidosItem("a", 2)], matriz=[[1, 2], []], valor_total=1.5, cliente=PedidosItem("c", 0), notas=[0.5], extra={"x": [1]})
    same = loja.pedidos.gravar(datetime.date(2026, 2, 1), [pedido], tag=["a b", "c"], x_loja=7)
    must(same == [pedido], f"o pedido voltou diferente: {same}")
    loja.sign_in_with_password("ana", "s:1")
    must(loja.pedidos.mudar(3, "n").item is None, "o item vazio")
    changed = loja.pedidos.mudar(3, "n", end=True, item=PedidosItem("z", 1))
    must(changed.nome == "n" and changed.end is True and changed.item == PedidosItem("z", 1), f"o mudar: {changed}")
    # Maior que uma mensagem da ponte: o corpo vem em pedaços.
    big = 'ç"\\\n' * 200_000
    must(loja.pedidos.mudar(3, big).nome == big, "o texto grande")
    form = loja.pedidos.anexar("olá", ApiUpload("a.bin", bytes([0, 255])), copias=2, outros=[ApiUpload.from_file(os.path.join(DIR, "disco.txt"))])
    for part in ["name=\"nome\"\r\n\r\nolá", "filename=\"a.bin\"", "name=\"copias\"\r\n\r\n2", "filename=\"disco.txt\"\r\nContent-Type: text/plain; charset=utf-8\r\n\r\ndo disco"]:
        must(part in form.body.decode("utf-8", "replace"), f"o formulário: {part!r} em {form.body!r}")
    must(b"\r\n\x00\xff\r\n" in form.body, "os bytes")
    must("outros" not in loja.pedidos.anexar("a", ApiUpload("b", b"")).text, "o que não foi dado")


@guarded
def ao_abrir(aylis, sender: "Form"):
    frmPrincipal.httpLoja.base_url = os.environ["TEST_LOJA_URL"]
    check_loja()
    frmPrincipal.httpApi.base_url = os.environ["TEST_API_URL"]
    api = Anexos(frmPrincipal.httpApi)
    must(api.status.consultar().name != "", "o status")
    try:
        api.conta.entrar("admin", "errada")
        must(False, "a senha errada passou")
    except ApiFault as e:
        must(e.is_unauthorized and e.message and "HTTP" not in e.message, f"a recusa: {e.status} {e.message}")
    api.sign_in(api.conta.entrar("admin", os.environ["TEST_PASSWORD"]).token)
    api.anexos.acompanhar(frmPrincipal.evtAvisos)


@guarded
def avisos_open(aylis, sender: "EventStreamClient"):
    api = Anexos(frmPrincipal.httpApi)
    item = api.anexos.enviar("ação & nota #1.txt", BIG)
    must(item.size == len(BIG) and item.owner == "admin", "o envio")
    page = api.anexos.listar(search="nota", limit=5)
    must(isinstance(page, rotas.AnexosListarReply) and page.items[0].id == item.id, "a lista")
    must(api.anexos.baixar(item.id).body == BIG, "o download")
    file = api.anexos.baixar_to(item.id, os.path.join(DIR, "copia.txt"))
    with open(file, encoding="utf-8") as f:
        must(f.read().encode() == BIG, "o arquivo")
    state["id"] = item.id
    api.anexos.conversar(frmPrincipal.wsConversa, item.id)


@guarded
def avisos_event(aylis, sender: "EventStreamClient", value: "ServerEvent"):
    if value.event == "enviado":
        # Chega no meio da espera de outro pedido: uma espera dentro da outra.
        must(len(Anexos(frmPrincipal.httpApi).anexos.listar().items) == 1, "a lista de dentro")
        state["sent"] = True
    if value.event == "apagado":
        state["deleted"] = True
    check_end(aylis)


def avisos_error(aylis, sender: "EventStreamClient", value: "str"):
    finish(aylis, "os avisos: " + value)


@guarded
def conversa_open(aylis, sender: "WebSocketClient"):
    sender.send("chegou?")


@guarded
def conversa_message(aylis, sender: "WebSocketClient", value: "str"):
    must('"text":"chegou?"' in value, "a mensagem: " + value)
    api = Anexos(frmPrincipal.httpApi)
    api.anexos.excluir(state["id"])
    try:
        api.anexos.consultar(state["id"])
        must(False, "o apagado respondeu")
    except ApiFault as e:
        must(e.status == 404, f"o apagado: {e.status}")
    state["gone"] = True
    check_end(aylis)
