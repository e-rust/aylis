"""Cliente mínimo do protocolo do aylis para backends em Python (via aylis-host).

O aylis-host inicia este processo e conversa por stdin/stdout: uma mensagem JSON por linha.

    aylis = Aylis()
    aylis.send("load", layout={...})        # comando sem esperar resposta
    nome = aylis.call("get", target="edtNome", prop="text")   # espera a resposta

    @aylis.on("btn_salvar_click")          # handler pelo nome usado no layout
    def salvar(event): ...

    @aylis.on("frmClientes.btn_salvar_click")   # só para o btnSalvar do frmClientes
    def salvar_cliente(event): ...

    aylis.show("frmLista")                  # outra janela (como Show)
    aylis.show_modal("frmCliente", lambda result: ...)   # result: "ok", "cancel"...

    aylis.run("FrmClientes")                # abre a janela e trata os eventos até fechar

O evento é a mensagem JSON da tela, como dict. No `on_click` do mouse, do toque ou da caneta,
`event.get("pointer")` diz onde, com que botão e com que teclas (`None` no clique do teclado ou
do código): `{"x", "y"}` no componente, `{"form_x", "form_y"}` no form, `"button"` (`primary`,
`secondary`, `middle`...), `"modifiers"` (`["ctrl", "shift"]`), `"kind"` (`mouse`, `touch`,
`pen`) e `"clicks"`.

    pointer = event.get("pointer")
    if pointer and "ctrl" in pointer["modifiers"]: ...

Threads: os handlers rodam na thread principal (a do `run`). De outra thread (uma consulta
demorada ao banco, um timer), use `aylis.send(...)` (só envia, é seguro) ou
`aylis.post(funcao)`, que roda `funcao()` na thread principal. `aylis.call(...)` só na thread principal: ele lê as respostas, e duas threads lendo
roubariam as mensagens uma da outra.

Por WebSocket (o backend em outra máquina): o backend espera a tela conectar,
`Aylis(listen="0.0.0.0:9000")`, e a tela conecta nele (`aylis-host --connect ws://...`). Atende
uma tela por vez e sem TLS: serve para desenvolvimento. Em produção, use a ponte
(`aylis-host --bridge`), que inicia um backend por tela.
"""

import base64
import concurrent.futures
import contextlib
import datetime
import hashlib
import decimal
import itertools
import json
import queue
import threading
import socket
import struct
import sys
import traceback


def _dialog_icon(icon, icon_color):
    """Os campos opcionais icon e icon_color do message_dlg e do prompt (só os que vieram)."""
    fields = {}
    if icon:
        fields["icon"] = icon
    if icon_color:
        fields["icon_color"] = icon_color
    return fields


class AylisError(Exception):
    pass


class WebSocket:
    """WebSocket mínimo (só a biblioteca padrão), do lado servidor: mensagens de texto."""

    @classmethod
    def accept(cls, address):
        """Espera uma conexão em `host:porta` (servidor) e faz o handshake."""
        host, port = address.rsplit(":", 1)
        server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        server.bind((host, int(port)))
        server.listen(1)
        log("esperando a tela em ws://%s" % address)
        conn, peer = server.accept()
        server.close()
        ws = cls.__new__(cls)
        ws.sock = conn
        request = b""
        while b"\r\n\r\n" not in request:
            chunk = conn.recv(1024)
            if not chunk:
                raise AylisError("a tela fechou a conexão no handshake")
            request += chunk
        head, ws.buffer = request.split(b"\r\n\r\n", 1)
        key = None
        for line in head.decode(errors="replace").split("\r\n"):
            if line.lower().startswith("sec-websocket-key:"):
                key = line.split(":", 1)[1].strip()
        if key is None:
            raise AylisError("pedido sem Sec-WebSocket-Key")
        accept = base64.b64encode(hashlib.sha1((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()
        conn.sendall(("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                      "Sec-WebSocket-Accept: %s\r\n\r\n" % accept).encode())
        log("tela conectada (%s:%d)" % peer)
        return ws

    def _recv_exact(self, n):
        while len(self.buffer) < n:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise EOFError()
            self.buffer += chunk
        data, self.buffer = self.buffer[:n], self.buffer[n:]
        return data

    def send(self, text):
        payload = text.encode("utf-8")
        # Do servidor para o cliente, sem máscara.
        header = bytes([0x81])
        n = len(payload)
        if n < 126:
            header += bytes([n])
        elif n < 65536:
            header += bytes([126]) + struct.pack(">H", n)
        else:
            header += bytes([127]) + struct.pack(">Q", n)
        self.sock.sendall(header + payload)

    def recv(self):
        """A próxima mensagem de texto (None quando a conexão fecha)."""
        parts = []
        try:
            while True:
                b0, b1 = self._recv_exact(2)
                opcode, n = b0 & 0x0F, b1 & 0x7F
                if n == 126:
                    n = struct.unpack(">H", self._recv_exact(2))[0]
                elif n == 127:
                    n = struct.unpack(">Q", self._recv_exact(8))[0]
                mask = self._recv_exact(4) if b1 & 0x80 else None
                data = self._recv_exact(n)
                if mask:
                    data = bytes(b ^ mask[i % 4] for i, b in enumerate(data))
                if opcode == 0x8:  # fechar
                    return None
                if opcode == 0x9:  # ping -> pong
                    self.sock.sendall(bytes([0x8A, 0x80 | len(data)]) + b"\0\0\0\0" + data)
                    continue
                if opcode in (0x1, 0x0):
                    parts.append(data)
                    if b0 & 0x80:
                        return b"".join(parts).decode("utf-8")
        except (EOFError, OSError):
            return None


class Delta:
    """As alterações de um apply_updates, para o backend gravar do jeito dele.

    Vêm na ordem de gravar (o mestre incluído antes dos itens; as exclusões do mestre por
    último). Cada alteração é um dict: ref, op ("insert", "update", "delete"), data_set,
    key, old, new e, no item incluído sob um mestre também incluído, master (ref do mestre e
    os campos de ligação). Ao aceitar o mestre com a chave gerada, os itens dele já recebem
    a chave antes de serem gravados::

        @aylis.on("gravar_pedidos")
        def gravar(event):
            delta = Delta(event)
            for change in delta:
                if change["op"] == "insert" and change["data_set"] == "cdsPedidos":
                    novo = db.execute("insert ... returning id", ...).fetchone()[0]
                    delta.accept(change, id=novo)
                ...
            event["reply"]["results"] = delta.results
    """

    def __init__(self, source):
        if isinstance(source, dict) and "args" in source:
            source = source["args"]
        if isinstance(source, str):
            source = json.loads(source)
        if isinstance(source, dict):
            self.data_set = source.get("data_set")
            changes = source.get("changes") or []
        else:
            self.data_set, changes = None, source
        self.changes = [dict(c, key=dict(c.get("key") or {}), new=dict(c.get("new") or {})) for c in changes]
        self.results = []

    def __iter__(self):
        return iter(self.changes)

    def __len__(self):
        return len(self.changes)

    def _of(self, op, data_set):
        return [c for c in self.changes if c["op"] == op and (data_set is None or c.get("data_set") == data_set)]

    def inserted(self, data_set=None):
        return self._of("insert", data_set)

    def updated(self, data_set=None):
        return self._of("update", data_set)

    def deleted(self, data_set=None):
        return self._of("delete", data_set)

    def of_data_set(self, data_set):
        return [c for c in self.changes if c.get("data_set") == data_set]

    def accept(self, change, **values):
        """Gravou; values são os que o banco definiu (a chave gerada). Os itens que dependem
        desta inclusão recebem a chave nos campos de ligação."""
        ref = change["ref"] if isinstance(change, dict) else change
        for other in self.changes:
            link = other.get("master")
            if not link or link.get("ref") != ref:
                continue
            for detail, master in (link.get("fields") or {}).items():
                if master in values:
                    for part in (other["new"], other["key"]):
                        if detail in part:
                            part[detail] = values[master]
        self.results.append({"ref": ref, "values": values} if values else {"ref": ref})

    def reject(self, change, message):
        """Não gravou: a mensagem vai para a tela e o registro continua pendente."""
        ref = change["ref"] if isinstance(change, dict) else change
        self.results.append({"ref": ref, "error": str(message)})


#: Um delta de exemplo (pedido novo com um item, um item alterado e um pedido excluído),
#: usado pelos selftests dos clientes para conferir o Delta sem banco.
SAMPLE_DELTA = (
    '{"data_set":"cdsPedidos","changes":['
    '{"ref":1,"op":"insert","data_set":"cdsPedidos","key":{"id":-1},"new":{"id":-1,"cliente":"Joao"}},'
    '{"ref":2,"op":"insert","data_set":"cdsItens","key":{"id":-2},"new":{"id":-2,"pedido_id":-1},'
    '"master":{"data_set":"cdsPedidos","ref":1,"fields":{"pedido_id":"id"}}},'
    '{"ref":3,"op":"update","data_set":"cdsItens","key":{"id":10},"old":{"produto":"A"},"new":{"produto":"B"}},'
    '{"ref":4,"op":"delete","data_set":"cdsPedidos","key":{"id":7},"old":{"id":7}}]}'
)


def delta_selftest():
    """O texto que todos os clientes escrevem ao conferir o Delta com o SAMPLE_DELTA."""
    delta = Delta(SAMPLE_DELTA)
    delta.accept(delta.inserted("cdsPedidos")[0], id=501)
    item = delta.inserted("cdsItens")[0]
    return "delta %d %d %d %s %d" % (len(delta.inserted()), len(delta.updated()), len(delta.deleted()), item["new"]["pedido_id"], len(delta.results))


class Color:
    """Uma cor do acesso tipado: RGBA (0 a 255) ou um nome do tema (`Color.of_token("primary")`),
    que acompanha a troca de tema."""

    def __init__(self, r=0, g=0, b=0, a=255, token=None):
        self.r, self.g, self.b, self.a, self.token = r, g, b, a, token

    @staticmethod
    def rgb(r, g, b, a=255):
        return Color(r, g, b, a)

    @staticmethod
    def hex(text):
        """`#RRGGBB`, `#RRGGBBAA` ou `#RGB`."""
        h = text.strip().lstrip("#")
        if len(h) == 3:
            h = "".join(c * 2 for c in h)
        try:
            r, g, b = int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16)
            a = int(h[6:8], 16) if len(h) >= 8 else 255
        except ValueError:
            raise AylisError("cor inválida: %r (use #RRGGBB ou #RRGGBBAA)" % text)
        return Color(r, g, b, a)

    @staticmethod
    def of_token(name):
        return Color(token=name.strip())

    @staticmethod
    def from_json(value):
        """O valor da tela (`#RRGGBB[AA]` ou um nome)."""
        if not isinstance(value, str) or not value:
            return Color()
        return Color.hex(value) if value.startswith("#") else Color.of_token(value)

    def to_json(self):
        if self.token:
            return self.token
        h = "#%02X%02X%02X" % (self.r, self.g, self.b)
        return h if self.a == 255 else h + "%02X" % self.a

    def __eq__(self, other):
        return isinstance(other, Color) and self.to_json() == other.to_json()

    def __hash__(self):
        return hash(self.to_json())

    def __repr__(self):
        return "Color(%r)" % self.to_json()


class Bounds:
    """Margens (`margins`, `padding`): esquerda, cima, direita e baixo."""

    def __init__(self, left=0.0, top=0.0, right=0.0, bottom=0.0):
        self.left, self.top, self.right, self.bottom = left, top, right, bottom

    @staticmethod
    def all(value):
        return Bounds(value, value, value, value)

    @staticmethod
    def symmetric(horizontal, vertical):
        return Bounds(horizontal, vertical, horizontal, vertical)

    @staticmethod
    def from_json(value):
        """O valor da tela: um número, `[h, v]`, `[l, t, r, b]` ou `{"left": ...}`."""
        if isinstance(value, (int, float)):
            return Bounds.all(value)
        if isinstance(value, list) and len(value) == 2:
            return Bounds.symmetric(value[0], value[1])
        if isinstance(value, list) and len(value) == 4:
            return Bounds(*value)
        if isinstance(value, dict):
            return Bounds(value.get("left", 0), value.get("top", 0), value.get("right", 0), value.get("bottom", 0))
        return Bounds()

    def to_json(self):
        return [self.left, self.top, self.right, self.bottom]

    def __eq__(self, other):
        return isinstance(other, Bounds) and self.to_json() == other.to_json()

    def __repr__(self):
        return "Bounds(%r, %r, %r, %r)" % (self.left, self.top, self.right, self.bottom)


def _num(v):
    """O número como a tela grava (`0.5`, `12`)."""
    return "%g" % v


class Shadow:
    """Uma sombra: o deslocamento (`dx`, `dy`), o desfoque, o espalhamento e a cor (sem cor, preto a
    25%). `None` no acesso tipado é sem sombra."""

    def __init__(self, dx=0.0, dy=0.0, blur=0.0, spread=0.0, color=None):
        self.dx, self.dy, self.blur, self.spread = dx, dy, blur, spread
        self.color = color if color is not None else Color(0, 0, 0, 64)

    @staticmethod
    def from_json(value):
        """`"dx dy desfoque [espalhamento] [#cor]"` (vazio ou inválido: None)."""
        numbers, color = [], None
        for token in str(value or "").replace(",", " ").split():
            try:
                numbers.append(float(token.removesuffix("px")))
            except ValueError:
                if color is not None or not token.startswith("#"):
                    return None
                color = Color.hex(token)
        if not 2 <= len(numbers) <= 4:
            return None
        return Shadow(numbers[0], numbers[1], numbers[2] if len(numbers) > 2 else 0.0, numbers[3] if len(numbers) > 3 else 0.0, color)

    def to_json(self):
        text = "%s %s %s" % (_num(self.dx), _num(self.dy), _num(self.blur))
        if self.spread:
            text += " " + _num(self.spread)
        return text + " " + self.color.to_json()

    def __eq__(self, other):
        return isinstance(other, Shadow) and self.to_json() == other.to_json()

    def __repr__(self):
        return "Shadow(%r)" % self.to_json()


class Easing:
    """Uma curva de suavização: uma das prontas (`Easing.OUT_QUAD`) ou a Bézier cúbica
    (`Easing.cubic_bezier(0.2, 0, 0, 1)`), como o `cubic-bezier()` do CSS."""

    NAMES = ("linear", "in_quad", "out_quad", "in_out_quad", "out_cubic", "in_out_cubic", "out_back")

    def __init__(self, name="linear", bezier=None):
        self.name, self.bezier = name, bezier

    @staticmethod
    def cubic_bezier(x1, y1, x2, y2):
        return Easing(None, (x1, y1, x2, y2))

    @staticmethod
    def from_json(value):
        text = str(value or "").strip()
        if text.startswith("cubic-bezier(") and text.endswith(")"):
            try:
                x1, y1, x2, y2 = (float(n) for n in text[13:-1].split(","))
                return Easing.cubic_bezier(x1, y1, x2, y2)
            except ValueError:
                return Easing()
        css = {"ease": (0.25, 0.1, 0.25, 1.0), "ease-in": (0.42, 0.0, 1.0, 1.0), "ease-out": (0.0, 0.0, 0.58, 1.0), "ease-in-out": (0.42, 0.0, 0.58, 1.0)}
        if text.lower() in css:
            return Easing.cubic_bezier(*css[text.lower()])
        plain = text.replace("-", "_").lower()
        return Easing(plain) if plain in Easing.NAMES else Easing()

    def to_json(self):
        if self.bezier is not None:
            return "cubic-bezier(%s)" % ", ".join(_num(v) for v in self.bezier)
        return self.name

    def __eq__(self, other):
        return isinstance(other, Easing) and self.to_json() == other.to_json()

    def __repr__(self):
        return "Easing(%r)" % self.to_json()


for _name in Easing.NAMES:
    setattr(Easing, _name.upper(), Easing(_name))


class Point:
    """Um ponto (`x`, `y`)."""

    def __init__(self, x=0.0, y=0.0):
        self.x, self.y = x, y

    def __eq__(self, other):
        return isinstance(other, Point) and (self.x, self.y) == (other.x, other.y)

    def __repr__(self):
        return "Point(%r, %r)" % (self.x, self.y)

    @staticmethod
    def list_from_json(value):
        """`"0.5,0 1,1 0,1"` (os que não são pontos ficam de fora)."""
        out = []
        for pair in str(value or "").split():
            try:
                x, y = pair.split(",")
                out.append(Point(float(x), float(y)))
            except ValueError:
                pass
        return out

    @staticmethod
    def list_to_json(points):
        return " ".join("%s,%s" % (_num(p.x), _num(p.y)) for p in points)


# O maior corpo que o código recebe de uma API (em caracteres): a tela pode estar no navegador de
# qualquer um, e não enche a memória do servidor.
API_REPLY_MAX = 256 * 1024 * 1024


class ApiFault(AylisError):
    """Por que um pedido a uma API não deu certo. O texto (`str(fault)`) já serve para o usuário."""

    def __init__(self, fault):
        super().__init__(fault.get("message") or "")
        #: O status da resposta; 0: a API não respondeu (a rede, o endereço, o prazo).
        self.status = fault.get("status") or 0
        self.message = fault.get("message") or ""
        #: Os campos recusados: (campo, motivo).
        self.fields = [(f.get("field") or "", f.get("message") or "") for f in fault.get("fields") or []]
        #: O corpo da resposta, como veio.
        self.body = fault.get("body") or ""

    @property
    def is_unauthorized(self):
        """Falta entrar, ou o token venceu."""
        return self.status == 401

    @property
    def is_offline(self):
        """A API não respondeu."""
        return self.status == 0


class ApiUpload:
    """Um arquivo para o campo de um formulário de uma API."""

    def __init__(self, name, body, type=""):
        #: O nome que a API recebe.
        self.name = name
        self.body = body
        #: O Content-Type; vazio: o da extensão do nome.
        self.type = type
        self.path = ""

    @classmethod
    def from_file(cls, path):
        """Um arquivo do computador da tela, lido por ela. É o que serve para um arquivo grande: os
        bytes não passam pela ligação entre a tela e o código."""
        out = cls("", b"")
        out.path = str(path)
        return out

    def _write(self):
        if self.path:
            return {"path": self.path, "type": self.type}
        return {"name": self.name, "type": self.type, "body": base64.b64encode(self.body).decode("ascii")}


class ApiReply:
    """A resposta de uma rota como veio: o status, os cabeçalhos (em minúsculas) e os bytes."""

    def __init__(self, reply):
        self.status = reply["status"]
        self.headers = reply["headers"]
        self.body = base64.b64decode(reply["body"])

    @property
    def text(self):
        return self.body.decode("utf-8", "replace")


class ApiBase:
    """A base do cliente gerado de uma API (`clients/<nome>.py`). Os pedidos vão pelo HttpClient do
    form, com o `base_url`, os limites e a credencial dele."""

    def __init__(self, http, key_header=None):
        self._http = http
        self._key_header = key_header

    def sign_in(self, token):
        """Manda o token em todos os pedidos deste HttpClient."""
        self._credential("Authorization", value="Bearer " + token)

    def sign_out(self):
        """Esquece a credencial."""
        self._credential("Authorization")
        if self._key_header:
            self._credential(self._key_header)

    def _credential(self, header, **value):
        self._http.aylis.call("api_credential", target=self._http.id, header=header, **value)

    def _json(self, method, path, **parts):
        return json.loads(self._http.aylis.api_call(self._http, method, path, **parts)["body"])

    def _done(self, method, path, **parts):
        self._http.aylis.api_call(self._http, method, path, **parts)

    def _raw(self, method, path, **parts):
        return ApiReply(self._http.aylis.api_call(self._http, method, path, bytes=True, **parts))

    def _save(self, method, path, file, **parts):
        return self._http.aylis.api_call(self._http, method, path, save_to=str(file), **parts)["file"]

    def _socket(self, socket, path, **parts):
        self._http.aylis.api_call(self._http, "GET", path, socket=socket.id, key_header=self._key_header, **parts)

    def _events(self, events, path, **parts):
        self._http.aylis.api_call(self._http, "GET", path, events=events.id, **parts)

    @staticmethod
    def _bytes(body):
        return base64.b64encode(body).decode("ascii")

    @staticmethod
    def _compact(values):
        """Sem os campos que ficaram sem valor."""
        return {name: value for name, value in values.items() if value is not None}

    @staticmethod
    def _date(value):
        return None if value is None else value.isoformat()


# ----- as rotas de uma API (ApiServer): o servidor roda na tela, e o código, aqui -----


class ApiError(AylisError):
    """A recusa de uma rota: o status e a mensagem vão para quem chamou. Qualquer outra exceção é um
    500, e o texto dela fica só no log."""

    def __init__(self, status, message="", fields=(), detail="", retry_after=None):
        super().__init__(message or detail)
        self.status = status
        self.message = message
        #: O que está errado em cada parâmetro: (nome, motivo).
        self.fields = [tuple(f) for f in fields]
        #: Só para o log.
        self.detail = detail
        #: Em quantos segundos vale tentar de novo.
        self.retry_after = retry_after

    @classmethod
    def bad_request(cls, message):
        return cls(400, message)

    @classmethod
    def invalid(cls, field, message):
        """Um parâmetro errado."""
        return cls(400, message, [(field, message)])

    @classmethod
    def unauthorized(cls):
        return cls(401, "Não autorizado")

    @classmethod
    def forbidden(cls):
        return cls(403, "Sem permissão")

    @classmethod
    def not_found(cls, what="Registro"):
        return cls(404, what + " não encontrado")

    @classmethod
    def conflict(cls, message):
        return cls(409, message)

    @classmethod
    def not_implemented(cls):
        return cls(501, "Rota ainda não implementada")

    def _write(self):
        return {"status": self.status, "message": self.message, "fields": [list(f) for f in self.fields], "detail": self.detail, "retry_after": self.retry_after}


def _api_json(value):
    """O que o json não sabe escrever: datas, decimais, bytes e objetos."""
    if hasattr(value, "isoformat"):
        return value.isoformat()
    if isinstance(value, decimal.Decimal):
        return int(value) if value == value.to_integral_value() else float(value)
    if isinstance(value, (bytes, bytearray)):
        return base64.b64encode(value).decode("ascii")
    if isinstance(value, (set, tuple)):
        return list(value)
    if hasattr(value, "__dict__"):
        return value.__dict__
    raise TypeError("%s não vira JSON" % type(value).__name__)


class ApiResponse:
    """A resposta de uma rota. Devolver outro valor (um dict, uma lista, um objeto) é o mesmo que
    ApiResponse.json(valor); None, uma resposta sem conteúdo."""

    def __init__(self, **body):
        self._body = body
        self._headers = {}

    @classmethod
    def json(cls, value):
        return cls(json=value)

    @classmethod
    def created(cls, value):
        """O 201 de um cadastro novo."""
        return cls(json=value).with_status(201)

    @classmethod
    def text(cls, text):
        return cls(text=text)

    @classmethod
    def bytes(cls, content_type, body):
        return cls(base64=base64.b64encode(body).decode("ascii"), content_type=content_type)

    @classmethod
    def file(cls, path, content_type=""):
        """Um arquivo do disco: o servidor o manda aos poucos, e o download pode continuar de onde parou."""
        return cls(file=str(path), content_type=content_type)

    @classmethod
    def no_content(cls):
        return cls()

    def with_status(self, status):
        self._body["status"] = status
        return self

    def with_header(self, name, value):
        self._headers[name] = str(value)
        return self

    def with_download(self, name):
        """O navegador grava com este nome, em vez de abrir."""
        self._body["download"] = name
        return self


class ApiUser:
    """Quem chamou."""

    def __init__(self, id, permissions=(), **claims):
        self.id = str(id)
        self.permissions = list(permissions)
        #: O que mais vai no token (a empresa, o nome).
        self.claims = claims

    def can(self, permission):
        return permission in self.permissions

    @classmethod
    def _read(cls, value):
        if value is None:
            return None
        out = cls(value["id"], value.get("permissions") or ())
        out.claims = value.get("claims") or {}
        return out

    def _write(self):
        return {"id": self.id, "permissions": self.permissions, "claims": self.claims}


class ApiCredentials:
    """O que o pedido trouxe para se identificar. kind: token, openid, api_key, basic ou custom."""

    def __init__(self, value):
        self.kind = value["kind"]
        #: No token e no openid, quem ele diz ser (já conferido).
        self.user = ApiUser._read(value.get("user"))
        self.provider = value.get("provider") or ""
        self.key = value.get("key") or ""
        #: No basic.
        self.name = value.get("name") or ""
        self.password = value.get("password") or ""


class ApiMessage:
    """Uma mensagem de uma rota que fica aberta."""

    def __init__(self, data, event="", id=""):
        #: str ou bytes.
        self.data = data
        self.event = event
        self.id = str(id)

    @classmethod
    def of_json(cls, value, event="", id=""):
        return cls(json.dumps(value, ensure_ascii=False, default=_api_json), event, id)

    def json(self):
        """O JSON que chegou; um texto que não é JSON é um 400."""
        try:
            return json.loads(self.data)
        except ValueError:
            raise ApiError.bad_request("A mensagem não está no formato esperado")

    @staticmethod
    def _of(message):
        if not isinstance(message, ApiMessage):
            message = ApiMessage(message) if isinstance(message, (str, bytes)) else ApiMessage.of_json(message)
        body = {"text": message.data} if isinstance(message.data, str) else {"base64": base64.b64encode(message.data).decode("ascii")}
        return {**body, "event": message.event, "id": message.id}


class ApiSockets:
    """Quem está ligado num grupo, ou as conexões de um usuário."""

    def __init__(self, ctx, **who):
        self._ctx = ctx
        self._who = who

    def send(self, message):
        """Manda a todos (um ApiMessage, um texto ou um valor, que vai em JSON). Devolve quantos."""
        return self._ctx.ask("sockets", message=ApiMessage._of(message), **self._who)

    def count(self):
        return self._ctx.ask("sockets", **self._who)

    def close(self):
        self._ctx.ask("sockets", close=True, **self._who)


class ApiSocket:
    """A conexão de uma rota WebSocket ou de eventos. Vale dentro da função; para falar com ela depois,
    ponha-a num grupo (join) e use ctx.sockets."""

    def __init__(self, ctx, value):
        self._ctx = ctx
        self.id = value["id"]
        #: Os grupos em que está.
        self.groups = value["groups"]

    def send(self, message):
        self._ctx._tell("send", message=ApiMessage._of(message))

    def join(self, group):
        """Entra num grupo. Confira antes se quem chama pode ver o assunto."""
        self._ctx._tell("join", group=group)

    def leave(self, group):
        self._ctx._tell("leave", group=group)

    def close(self):
        self._ctx._tell("close")


class ApiFile:
    """Um arquivo enviado. O nome é o que quem enviou disse: nunca o use para montar um caminho."""

    def __init__(self, ctx, field, index, value):
        self._ctx, self._field, self._index = ctx, field, index
        self.name = value["name"]
        self.content_type = value["content_type"]
        self.size = value["size"]

    def bytes(self):
        return self._ctx._pieces("file", name=self._field, index=self._index)

    def save(self, path):
        """Grava no disco, sem passar pela memória deste programa."""
        self._ctx.ask("save_file", name=self._field, index=self._index, path=str(path))


class ApiDb:
    """O banco da API (o Database do projeto), com o pool e o usuário nas triggers."""

    def __init__(self, ctx, name):
        self._ctx = ctx
        self._name = name

    def query(self, sql, **params):
        """As linhas, cada uma um dict: db.query("select * from x where id = :id", id=3)."""
        found = self._ctx.ask("query", db=self._name, sql=sql, params=params)
        return [dict(zip(found["columns"], row)) for row in found["rows"]]

    def first(self, sql, **params):
        """A primeira linha, ou None."""
        rows = self.query(sql, **params)
        return rows[0] if rows else None

    def value(self, sql, **params):
        """A primeira coluna da primeira linha, ou None."""
        row = self.first(sql, **params)
        return next(iter(row.values())) if row else None

    def execute(self, sql, **params):
        """Roda um comando e devolve quantas linhas mudou."""
        return self._ctx.ask("execute", db=self._name, sql=sql, params=params)

    @contextlib.contextmanager
    def transaction(self):
        """Tudo ou nada: with db.transaction(): ... confirma no fim; uma exceção desfaz."""
        self._ctx.ask("begin", db=self._name)
        try:
            yield self
        except BaseException:
            self._ctx.ask("rollback")
            raise
        self._ctx.ask("commit")


class ApiContext:
    """O pedido em volta dos parâmetros. Vale só dentro da função da rota."""

    def __init__(self, api, number, value):
        self._api = api
        self._number = number
        self._answers = queue.Queue()
        self.method = value["method"]
        self.path = value["path"]
        #: O método e o caminho como no cadastro.
        self.route = value["route"]
        self.query = value["query"]
        #: Os cabeçalhos, com o nome em minúsculas.
        self.headers = value["headers"]
        self.remote = value["remote"]
        self.request_id = value["request_id"]
        #: Quem chamou (None numa rota pública).
        self.user = ApiUser._read(value.get("user"))

    def header(self, name):
        return self.headers.get(name.lower())

    def ask(self, op, **fields):
        """Um pedido ao servidor da API, pelo nome (docs/api.md tem a lista)."""
        self._api._write({"cmd": "api_ask", "api": self._number, "op": op, **fields})
        answer = self._answers.get()
        error = answer.get("error")
        if error:
            raise ApiError(error["status"], error["message"], error["fields"], error["detail"], error["retry_after"])
        return answer.get("result")

    def _tell(self, op, **fields):
        self._api._write({"cmd": "api_tell", "api": self._number, "op": op, **fields})

    def _pieces(self, op, **fields):
        out = bytearray()
        while True:
            piece = self.ask(op, offset=len(out), **fields)
            out += base64.b64decode(piece["base64"])
            if not piece["more"]:
                return bytes(out)

    def body(self):
        """O corpo como veio."""
        return self._pieces("body")

    def read(self):
        """O próximo pedaço do corpo de uma rota com stream_body (vazio: acabou)."""
        return base64.b64decode(self.ask("read")["base64"])

    def save_body(self, path):
        """Grava o corpo de uma rota com stream_body num arquivo e devolve o tamanho."""
        return self.ask("save_body", path=str(path))

    def db(self, name=""):
        """O banco da API, ou outro Database pelo nome."""
        return ApiDb(self, name)

    def transaction(self):
        """Uma transação do banco da API: with ctx.transaction() as db: ..."""
        return self.db().transaction()

    def issue_token(self, user):
        """O JWT do usuário, para a resposta do login."""
        return self.ask("issue_token", user=user._write())

    def open_session(self, user):
        """Abre uma sessão: os tokens de acesso e de renovação, prontos para devolver."""
        return self.ask("open_session", user=user._write())

    def renew_session(self, token, check):
        """Troca o token de renovação. check(user) devolve o usuário como está agora, ou recusa com
        um ApiError (e a sessão fecha)."""
        found = ApiUser._read(self.ask("renew_session", token=token)["check"])
        try:
            user = check(found)
        except ApiError as e:
            return self.ask("checked", error=e._write())
        return self.ask("checked", user=user._write())

    def close_session(self):
        self.ask("close_session")

    def lock(self, name):
        """Um pedido por vez com este nome, até o fim da função; ocupado, é um 409."""
        self.ask("lock", name=name)

    def clear_cache(self, name):
        """Limpa as respostas guardadas com este nome (o cache_names das rotas)."""
        self.ask("clear_cache", name=name)

    def sockets(self, group):
        """Quem está ligado e entrou no grupo."""
        return ApiSockets(self, group=group)

    def user_sockets(self, user):
        return ApiSockets(self, user=str(user))

    def hash_password(self, password):
        """O que se guarda no lugar da senha."""
        return self.ask("hash_password", password=password)

    def verify_password(self, password, stored):
        """Confere a senha com o que foi guardado (None: não há usuário, e leva o mesmo tempo)."""
        return self.ask("verify_password", password=password, hash=stored)


class ApiChange:
    """Um registro de um ApiTable prestes a ser gravado."""

    def __init__(self, value):
        self.table = value["table"]
        #: insert, update ou delete.
        self.kind = value["kind"]
        self.key = value["key"]
        #: O registro como está no banco (vazio numa inclusão).
        self.old = value["old"]
        #: O que vai ser gravado: a função muda, tira e acrescenta à vontade.
        self.new = value["new"]

    def value(self, column):
        """O valor da coluna depois de gravar."""
        return self.new.get(column, self.old.get(column))


class _Api:
    """Os pedidos da API: cada um numa thread, sem a dos eventos."""

    def __init__(self, write):
        self._write = write
        self.handlers = {}
        self._calls = {}
        self._pool = concurrent.futures.ThreadPoolExecutor(512, "api")

    def receive(self, message):
        """True: a mensagem era da API."""
        event = message.get("event")
        if event == "api":
            ctx = ApiContext(self, message["api"], message["context"])
            self._calls[message["api"]] = ctx
            self._pool.submit(self._run, ctx, message)
        elif event == "api_answer":
            ctx = self._calls.get(message["api"])
            if ctx is not None:
                ctx._answers.put(message)
        else:
            return False
        return True

    def close(self):
        """A tela saiu: quem espera uma resposta desiste."""
        for ctx in list(self._calls.values()):
            ctx._answers.put({"error": ApiError(503, "", detail="o servidor fechou")._write()})
        self._pool.shutdown(wait=False)

    def _run(self, ctx, message):
        try:
            function = self.handlers.get(message["handler"])
            if function is None:
                raise ApiError(501, "Rota ainda não implementada", detail="a função %s não existe no código" % message["handler"])
            reply = self._call(function, ctx, message)
        except ApiError as e:
            reply = {"error": e._write()}
        except Exception as e:
            reply = {"error": ApiError(500, detail="%s: %s" % (message["handler"], "".join(traceback.format_exception(type(e), e, e.__traceback__))))._write()}
        self._calls.pop(ctx._number, None)
        try:
            self._write({"cmd": "api_reply", "api": ctx._number, **reply})
        except Exception as e:
            self._write({"cmd": "api_reply", "api": ctx._number, "error": ApiError(500, detail=repr(e))._write()})

    def _call(self, function, ctx, message):
        kind = message["call"]
        if kind == "auth":
            return {"user": function(ApiCredentials(message["credentials"]), ctx)._write()}
        if kind == "task":
            function(ctx)
            return {}
        if kind == "table":
            change = ApiChange(message["change"])
            function(change, ctx)
            return {"new": change.new}
        values = ApiValues(ctx, message["request"])
        if kind == "route":
            out = function(values, ctx)
            if out is None:
                return {}
            if not isinstance(out, ApiResponse):
                out = ApiResponse.json(out)
            return {**out._body, "headers": out._headers}
        socket = ApiSocket(ctx, message["socket"])
        if kind == "message":
            content = message["message"]
            data = content["text"] if "text" in content else base64.b64decode(content["base64"])
            function(values, ApiMessage(data), socket, ctx)
        else:
            function(values, socket, ctx)
        return {}


class ApiValues:
    """Os parâmetros de um pedido, já conferidos: o pedido tipado gerado lê daqui."""

    def __init__(self, ctx, values):
        self._ctx = ctx
        self.values = values

    def get(self, name):
        return self.values.get(name)

    def date(self, name):
        value = self.values.get(name)
        return None if value is None else datetime.date.fromisoformat(value)

    def files(self, name):
        return [ApiFile(self._ctx, name, i, v) for i, v in enumerate(self.values.get(name) or [])]

    def file(self, name):
        return next(iter(self.files(name)), None)

    def fields(self, name):
        """Os campos de um objeto, para o tipo gerado dele (None: não veio)."""
        value = self.values.get(name)
        return None if value is None else ApiValues(self._ctx, value)

    def fields_list(self, name):
        """Os campos de cada objeto de uma lista (None: não veio)."""
        value = self.values.get(name)
        return None if value is None else [ApiValues(self._ctx, v) for v in value]


class AylisComponent:
    """Um componente de um form, pelo id dele na tela (resolvido quando a instância do form é
    montada). As classes de cada componente (Button, Label...) vêm do components.py gerado."""

    def __init__(self, aylis, id, name):
        self.aylis = aylis
        self.id = id
        self.name = name

    def _get(self, prop):
        return self.aylis.call("get", target=self.id, prop=prop)

    def _set(self, prop, value):
        self.aylis.send("set", target=self.id, props={prop: value})

    def _get_ref(self, prop):
        """A referência a outro componente (`popup_menu`, `data_source`), ou None."""
        info = self.aylis.call("get", target=self.id, prop=prop, ref=True)
        return AylisComponent(self.aylis, info["id"], info["name"]) if info else None

    def _set_ref(self, prop, component):
        self._set(prop, component.id if component is not None else None)

    def _component(self, info):
        """O componente que um método devolveu (com `ref=True`: o id e o nome), ou None."""
        return AylisComponent(self.aylis, info["id"], info["name"]) if info else None


    def set_focus(self):
        self.aylis.send("focus", target=self.id)


class AylisForm(AylisComponent):
    """A base dos forms: cada form aberto na tela tem a sua instância
    (duas janelas do mesmo form, duas instâncias), com os componentes resolvidos ao abrir. A
    classe gerada de cada form monta os componentes em bind."""

    def __init__(self, aylis, id, name):
        super().__init__(aylis, id, name)
        self._parts = []

    def bind(self, components):
        """Monta os componentes a partir da lista da tela (a classe gerada sobrescreve)."""

    def _resolve(self, components, name, cls_name, cls):
        item = next((c for c in components if c["name"] == name), None)
        if item is None:
            raise AylisError("o form %s não bate com o código: falta o componente %s (%s)" % (self.name, name, cls_name))
        if item["class"] != cls_name:
            raise AylisError("o form %s não bate com o código: %s é %s no form e %s no código" % (self.name, name, item["class"], cls_name))
        part = cls(self.aylis, item["id"], name)
        self._parts.append(part)
        return part

    def _resolve_optional(self, components, name, cls):
        item = next((c for c in components if c["name"] == name), None)
        if item is None:
            return None
        part = cls(self.aylis, item["id"], name)
        self._parts.append(part)
        return part

    def component_by_id(self, id):
        """O componente deste form com o id (o do evento)."""
        if id == self.id:
            return self
        return next((p for p in self._parts if p.id == id), None)

    def show(self):
        self.aylis.send("show", target=self.id)

    def close(self):
        self.aylis.send("close", target=self.id)


class CurrentForm:
    """O frmX do components.py gerado: repassa tudo para a janela do form cujo evento está
    rodando (a primeira, fora dos handlers). O `from .components import frmX` dos arquivos dos
    forms guarda este objeto, que não muda; a janela por trás dele muda a cada evento."""

    def __init__(self, name):
        object.__setattr__(self, "_name", name)
        object.__setattr__(self, "_form", None)

    def _activate(self, form):
        object.__setattr__(self, "_form", form)

    def __getattr__(self, attr):
        form = object.__getattribute__(self, "_form")
        if form is None:
            raise AylisError("o form %s ainda não foi aberto" % object.__getattribute__(self, "_name"))
        return getattr(form, attr)

    def __setattr__(self, attr, value):
        form = object.__getattribute__(self, "_form")
        if form is None:
            raise AylisError("o form %s ainda não foi aberto" % object.__getattribute__(self, "_name"))
        setattr(form, attr, value)


_form_classes = {}


def register_form_class(name, cls, activate):
    """Registra a classe de um form (o components.py gerado faz): cada form com esse nome
    aberto na tela vira uma instância dela; activate a torna a atual."""
    _form_classes[name.lower()] = (cls, activate)


class Aylis:
    # A versão do protocolo do aylis que este cliente fala (o hello, a primeira mensagem).
    PROTOCOL = 1
    _greeted = False
    # As rotas de uma API (o on_api) e a fila da thread que lê a tela por elas.
    _api = None
    _arrived = None

    def __init__(self, listen=None):
        """Sem `listen`, conversa por stdin/stdout (o aylis-host inicia este processo). Com
        `listen="host:porta"`, espera a tela conectar (aylis-host --connect)."""
        self._ids = itertools.count(1)
        self._handlers = {}
        # As instâncias dos forms, pelo id do form na tela.
        self._forms = {}
        # Os forms liberados na tela (o aviso __freed).
        self._freed = set()
        # Envio de qualquer thread: uma mensagem por vez (senão as linhas se misturam).
        self._write_lock = threading.Lock()
        self._main = threading.current_thread()
        self._posted = queue.Queue()
        self._queued = []
        self._lines = []
        # As respostas de um call de fora que chegaram durante um de dentro.
        self._answers = {}
        # Esperando um diálogo (message_dlg, show_modal sem on_close): os eventos rodam já.
        self._waiting = 0
        # Handlers rodando: um evento que pergunta roda já, mesmo com um deles num call.
        self._running = 0
        # As respostas dos eventos que perguntam em andamento (a última é a do handler que roda),
        # para o reply() do handler tipado, que não recebe o evento.
        self._replies = []
        self._ws = WebSocket.accept(listen) if listen else None
        if self._ws is None:
            # O protocolo é UTF-8 nos dois sentidos (o padrão do Windows não é).
            sys.stdin.reconfigure(encoding="utf-8")
            sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")

    # ----- envio -----

    def _greet(self):
        """A primeira mensagem para a tela: a versão do protocolo (a tela recusa tudo antes)."""
        if not self._greeted:
            self._greeted = True
            self._write({"cmd": "hello", "protocol": self.PROTOCOL, "client": "python", "features": ["done"]})

    def _write(self, message):
        text = json.dumps(message, ensure_ascii=False, default=_api_json)
        with self._write_lock:
            if self._ws is not None:
                self._ws.send(text)
                return
            sys.stdout.write(text + "\n")
            sys.stdout.flush()

    def post(self, function):
        """Roda function() na thread principal do backend (pode chamar de qualquer thread).
        A tela responde a um pedido vazio, o que acorda o laço de eventos para rodar a função."""
        self._posted.put(function)
        self._greet()
        self._write({"id": "__post", "cmd": "tr", "text": ""})

    def post_to(self, owner, function):
        """Como o post, ligado a um form: se ele foi liberado até lá (a janela fechou e saiu),
        function não roda."""
        self.post(lambda: None if owner.id in self._freed else function())

    def _run_posted(self):
        while True:
            try:
                function = self._posted.get_nowait()
            except queue.Empty:
                return
            try:
                function()
            except Exception as exc:  # uma função com erro não derruba o backend
                log("erro numa função de post:", repr(exc))

    def reply(self, name, value):
        """Dentro de um evento que pergunta: grava um campo da resposta, como o
        event["reply"][name] do handler que recebe o evento inteiro (o handler tipado não o
        recebe). reply("key", "") no on_key_down engole a tecla; uma exceção recusa.
        Fora de um evento que pergunta, não faz nada."""
        if self._replies and self._replies[-1] is not None:
            self._replies[-1][name] = value

    def send(self, cmd, **fields):
        """Envia um comando sem esperar resposta (erros chegam como evento "error")."""
        self._greet()
        self._write({"cmd": cmd, **fields})

    def call(self, cmd, **fields):
        """Envia um comando e espera o resultado. Eventos que chegarem antes ficam na fila.
        Só na thread principal (de outra, use send ou post)."""
        if threading.current_thread() is not self._main:
            raise AylisError("call() só na thread principal; de outra thread use send() ou post()")
        self._greet()
        request_id = next(self._ids)
        self._write({"id": request_id, "cmd": cmd, **fields})
        while True:
            message = self._answers.pop(request_id, None) or self._read()
            if message is None:
                raise AylisError("a tela foi fechada")
            if message.get("id") == request_id:
                if "error" in message:
                    raise AylisError(message["error"])
                return message.get("result")
            if message.get("id") == "__post" and self._waiting > 0:
                self._run_posted()  # esperando um diálogo, os post também rodam
                continue
            if message.get("event") == "ping" and self._waiting > 0:
                self.send("pong")  # a sincronia dos roteiros: o que veio antes já rodou
                continue
            # Esperando um diálogo, os eventos (os do modal) rodam já; um evento que pergunta
            # também (o data post do próprio backend dispara o before_post).
            if isinstance(message.get("id"), int):
                self._answers[message["id"]] = message
                continue
            event = message.get("event")
            if event and event not in ("closed", "ping") and (self._waiting > 0 or ("ask" in message and self._running < 8)):
                self._handle(message)
                continue
            self._queued.append(message)

    def _wait_call(self, cmd, **fields):
        self._waiting += 1
        # O que chegou antes (enquanto outro call esperava) roda já.
        queued, self._queued = self._queued, []
        for message in queued:
            event = message.get("event")
            if message.get("id") == "__post":
                self._run_posted()
            elif event == "ping":
                self.send("pong")
            elif event and event not in ("closed", "error"):
                self._handle(message)
            else:
                self._queued.append(message)
        try:
            return self.call(cmd, wait=True, **fields)
        finally:
            self._waiting -= 1

    def api_call(self, http, method, path, **parts):
        """Chama uma rota pelo HttpClient `http` e espera a resposta, com os eventos rodando (o
        cliente gerado de uma API usa: veja ApiBase). Uma recusa levanta ApiFault."""
        reply = self._wait_call("api_call", target=http.id, method=method, path=path, **parts)
        if "fault" in reply:
            raise ApiFault(reply["fault"])
        # Uma resposta grande vem em pedaços: a ponte não aceita uma mensagem enorme da tela.
        body, size, more = [reply.get("body", "")], len(reply.get("body", "")), reply.get("more")
        while more is not None:
            part = self.call("api_part", more=more)
            body.append(part["body"])
            size += len(part["body"])
            more = part.get("more")
            if not part["body"] or size > API_REPLY_MAX:
                raise AylisError("a resposta da API é grande demais para o código: grave-a em disco (a função _to)")
        reply["body"] = "".join(body)
        return reply

    def create_form(self, name):
        """Cria um form do projeto; se já existe, devolve o mesmo."""
        return self.call("create_form", name=name)

    def show(self, form):
        """Abre o form numa janela, sem bloquear os outros (como Show)."""
        self.send("show", target=form)

    def show_modal(self, form, on_close=None, container=None):
        """Abre o form como modal. Sem on_close, espera ele fechar e devolve o resultado
        ("ok", "cancel"...), e os eventos continuam rodando. Com
        on_close, não bloqueia: on_close(result) recebe o resultado. Com container (um
        componente de outro form, como a página de uma aba), o modal fica só nele e o resto
        da tela continua respondendo."""
        extra = {"container": container} if container else {}
        if on_close is None:
            return self._wait_call("show_modal", target=form, **extra)
        handler = None
        if on_close is not None:
            handler = "__modal_%d" % next(self._ids)

            def done(event):
                del self._handlers[handler]
                on_close(event.get("args"))

            self._handlers[handler] = done
        self.send("show_modal", target=form, handler=handler, **extra)

    def close(self, form):
        """Fecha o form (o on_close_query pode impedir). Fechar o principal encerra."""
        return self.call("close", target=form)

    def tr(self, text, *values):
        """O texto no idioma do aplicativo (locales/<idioma>.json do projeto);
        {0}, {1}... no texto traduzido recebem os values: tr("Olá, {0}", nome)."""
        if values:
            return self.call("tr", text=text, values=list(values))
        return self.call("tr", text=text)

    def tr_plural(self, count, one, other, *values):
        """A quantidade no idioma do aplicativo: tr_plural(n, "{0} arquivo", "{0} arquivos");
        {0} é a quantidade, e os values vão para {1}, {2}..."""
        fields = {"count": count, "one": one, "other": other}
        if values:
            fields["values"] = list(values)
        return self.call("tr_plural", **fields)

    def set_language(self, language):
        """Troca o idioma com o app aberto (formatos e textos da tela)."""
        self.send("set_language", language=language)

    def put_resource(self, path, data):
        """Guarda um arquivo (bytes) na memória da tela com o caminho `path` (`anexos/1.png`): o
        `image` de um `Image` ou a imagem de um `Markdown` com esse caminho mostram estes bytes.
        Tire com `remove_resource` quando não precisar mais (o Aylis não limpa sozinho)."""
        self.send("put_resource", path=path, base64=base64.b64encode(data).decode("ascii"))

    def remove_resource(self, path):
        """Tira da memória um arquivo de `put_resource`."""
        self.send("remove_resource", path=path)

    def toast(self, text):
        """Aviso rápido no rodapé da tela, que some sozinho."""
        self.send("toast", text=text)

    @contextlib.contextmanager
    def profile(self, name):
        """Marca um trecho no profiler da IDE (a faixa "Marcas"):
        with aylis.profile("consulta"): ..."""
        self.send("profile_begin", name=name)
        try:
            yield
        finally:
            self.send("profile_end")

    def message_dlg(self, text, kind="information", buttons=("ok",), on_close=None, icon=None, icon_color=None):
        """Caixa de mensagem (como o MessageDlg). kind: information, warning, error,
        confirmation; buttons: "ok", "cancel", "yes", "no"... Sem on_close, espera e devolve o
        botão ("yes"), e os eventos continuam rodando. Com
        on_close, não bloqueia: on_close(result) recebe o botão escolhido. icon (nome de
        ícone) e icon_color (token do tema, como "danger", ou "#rrggbb") trocam o ícone do tipo."""
        extra = _dialog_icon(icon, icon_color)
        if on_close is None:
            return self._wait_call("message_dlg", text=text, kind=kind, buttons=list(buttons), **extra)
        handler = None
        if on_close is not None:
            handler = "__msg_%d" % next(self._ids)

            def done(event):
                del self._handlers[handler]
                on_close(event.get("args"))

            self._handlers[handler] = done
        return self.call("message_dlg", text=text, kind=kind, buttons=list(buttons), handler=handler, **extra)

    def prompt(self, title, label, value="", required=False, on_close=None, icon=None, icon_color=None):
        """A pergunta com um campo de texto (OK e Cancelar). Sem on_close, espera e devolve o
        texto digitado, ou None no Cancelar, e os eventos continuam rodando. Com on_close, não
        bloqueia: on_close(texto ou None). required não deixa confirmar vazio."""
        fields = {"title": title, "label": label, "value": value, **_dialog_icon(icon, icon_color)}
        if required:
            fields["required"] = True
        if on_close is None:
            return self._wait_call("prompt", **fields)
        handler = "__prompt_%d" % next(self._ids)

        def done(event):
            del self._handlers[handler]
            on_close(event.get("args"))

        self._handlers[handler] = done
        return self.call("prompt", handler=handler, **fields)

    def field_decimal(self, dataset, field):
        """O valor de um campo decimal (Currency, BCD) como Decimal, exato: o protocolo manda o
        texto, e ele nunca passa por float (0.1 + 0.2 continua 0.3). None se o campo é nulo."""
        value = self.data(dataset, "value", field=field)
        return None if value is None else decimal.Decimal(str(value))

    def execute(self, dialog):
        """Abre um OpenDialog/SaveDialog; o caminho chega no on_select do componente."""
        self.send("execute", target=dialog)

    def data(self, target, op, **fields):
        """Atalho para operações de dados: aylis.data("cdsClientes", "next")."""
        return self.call("data", target=target, op=op, **fields)

    # ----- eventos -----

    def on(self, handler_name):
        def register(function):
            self._handlers[handler_name] = function
            return function
        return register

    def on_api(self, name, function):
        """Registra a função de uma rota, uma tarefa ou uma conferência pelo nome do cadastro
        ("dmClientes.obter"). Ela roda numa thread própria: não use os componentes nela (leve
        o que for da tela com post). O código gerado chama."""
        if self._api is None:
            # Um evento demorado na thread principal não pode segurar os pedidos: outra lê.
            self._api = _Api(self._write)
            self._arrived = queue.Queue()
            threading.Thread(target=self._read_all, name="aylis-read", daemon=True).start()
        self._api.handlers[name] = function

    def _read_all(self):
        while True:
            message = self._read_message()
            if message is None:
                self._api.close()
            elif self._api.receive(message):
                continue
            self._arrived.put(message)
            if message is None:
                return

    def api_send(self, message, group=None, user=None):
        """De um evento: manda a quem está ligado na API, no grupo ou do usuário (nas rotas, use
        ctx.sockets)."""
        who = {"user": str(user)} if user is not None else {"group": group or ""}
        self._write({"cmd": "api_send", "message": ApiMessage._of(message), **who})

    def api_clear_cache(self, name):
        """De um evento: limpa as respostas guardadas com este nome (nas rotas, ctx.clear_cache)."""
        self._write({"cmd": "api_clear_cache", "name": name})

    def _read(self):
        return self._arrived.get() if self._arrived is not None else self._read_message()

    def _read_message(self):
        if self._ws is not None:
            while not self._lines:
                text = self._ws.recv()
                if text is None:
                    return None
                self._lines.extend(l for l in text.split("\n") if l.strip())
            return json.loads(self._lines.pop(0))
        line = sys.stdin.readline()
        if not line:
            return None
        return json.loads(line)

    def form_instance(self, form, id):
        """A instância do form da tela (criada e montada na primeira vez), já como a atual;
        None se a classe dele não foi registrada. Um form que não bate com o código levanta
        AylisError."""
        entry = _form_classes.get((form or "").lower())
        if entry is None:
            return None
        cls, activate = entry
        instance = self._forms.get(id)
        if instance is None:
            instance = cls(self, id, form)
            instance.bind(self.call("components", target=id))
            self._forms[id] = instance
        activate(instance)
        return instance

    def create_form(self, form, another=False):
        """Cria o form na tela e devolve a instância dele; another: mais uma janela do mesmo form."""
        created = self.call("create_form", name=form, new=another)
        return self.form_instance(form, created["id"])

    def run(self, form=None):
        """Abre a janela e trata os eventos até ela fechar. Sem form, abre o principal
        do projeto (aylis-host --project)."""
        self.call("run", form=form)
        # A instância do form principal antes do primeiro evento (o código pode usar frmX).
        if form:
            found = self.call("find", name=form)
            if isinstance(found, int):
                self.form_instance(form, found)
        self.loop()

    def loop(self):
        while True:
            self._run_posted()
            message = self._queued.pop(0) if self._queued else self._read()
            if message is None or message.get("event") == "closed":
                return
            if message.get("id") == "__post":
                continue  # só acordou o laço (as funções de post rodam no começo da volta)
            if message.get("event") == "ping":
                # Sincronia (roteiros de teste): responde depois de tratar tudo que veio antes.
                self.send("pong")
                continue
            if message.get("event") == "error":
                log("erro na tela:", message.get("message"), "(comando:", message.get("cmd"), ")")
                continue
            self._handle(message)

    def _handle(self, message):
        """Roda o handler do evento. Um evento que pergunta (com "ask") recebe a resposta
        quando o handler termina: o message["reply"] (can_close, key, data, label, accept)
        ou, com exceção, a recusa com a mensagem (a tela mostra)."""
        if message.get("event") == "__freed":
            # Forms liberados na tela: as instâncias saem e os post_to deles não rodam.
            for form_id in message.get("forms") or []:
                self._freed.add(form_id)
                self._forms.pop(form_id, None)
            return
        message["reply"] = {}
        ask = message.get("ask")
        # Primeiro o handler do form ("frmClientes.btn_salvar_click"), depois o geral.
        name = message.get("handler")
        form = message.get("form")
        handler = self._handlers.get("%s.%s" % (form, name)) if form else None
        if handler is None:
            handler = self._handlers.get(name)
        self._running += 1
        self._replies.append(message["reply"] if ask is not None else None)
        try:
            if handler is None:
                log("evento sem handler:", message.get("handler"))
            else:
                # A janela do evento vira a atual (frmX aponta para ela durante o handler).
                if message.get("form_id") is not None:
                    self.form_instance(form, message["form_id"])
                handler(message)
            if ask is not None:
                self.send("answer", ask=ask, values=message["reply"])
        except Exception as exc:  # um handler com erro não derruba o backend
            if ask is not None:
                self.send("answer", ask=ask, error=str(exc))
            else:
                log("erro no handler", message.get("handler"), "->", repr(exc))
                # A tela mostra o erro ao usuário.
                self.send("exception", message=str(exc), path=form or "", handler=name or "")
        finally:
            self._running -= 1
            self._replies.pop()
            # O handler terminou: a tela deixa de mostrar o backend ocupado.
            if message.get("seq") is not None:
                self.send("done", seq=message["seq"])


def handler(name):
    """Marca um método de uma Session como handler ("btn_ok_click" ou
    "frmVendas.btn_ok_click")."""
    def mark(function):
        function._aylis_handler = name
        return function
    return mark


class Session(Aylis):
    """Uma tela ligada pela ponte com --sessions (aylis-host --bridge ... --sessions): um
    processo atende todas as telas, e cada uma ganha uma instância desta classe, numa thread
    própria (um handler demorado não trava as outras telas; uma exceção fica nela).

    Guarde o estado do usuário nos atributos (self.total), nunca em variáveis globais: elas
    são de todos. A API é a do Aylis (call, send, toast, message_dlg, data...).

        class Vendas(aylis_client.Session):
            form = "frmVendas"

            def started(self):
                self.total = 0
                self.run()

            @aylis_client.handler("btn_somar_click")
            def somar(self, event):
                self.total += 1

        aylis_client.serve(Vendas)
    """

    # O form que run() abre (None: o principal do projeto).
    form = None

    def __init__(self, server, number):
        # Sem o __init__ do Aylis: o stdin e o stdout são do servidor.
        self._server = server
        self.number = number
        self._ids = server._ids
        self._write_lock = server._write_lock
        self._main = None
        self._posted = queue.Queue()
        self._queued = []
        self._lines = []
        self._answers = {}
        self._ws = None
        self._inbox = queue.Queue()
        self._forms = {}
        self._freed = set()
        self._waiting = 0
        self._running = 0
        # As respostas dos eventos que perguntam (o reply() do handler tipado), como no Aylis.
        self._replies = []
        self._handlers = {}
        for attribute in dir(type(self)):
            function = getattr(self, attribute, None)
            name = getattr(function, "_aylis_handler", None)
            if name:
                self._handlers[name] = function

    def _write(self, message):
        self._server._write({**message, "session": self.number})

    def _read(self):
        return self._inbox.get()

    def post(self, function):
        """Roda function() na thread desta sessão (pode chamar de qualquer thread)."""
        self._posted.put(function)
        self._inbox.put({"id": "__post"})

    def run(self, form=None):
        """Abre a tela desta sessão (os eventos começam depois de started)."""
        self.call("run", form=form or self.form)

    def started(self):
        """A tela conectou: monte o estado e abra o form (o padrão: run())."""
        self.run()

    def closed(self):
        """A tela saiu (fechou o app ou caiu a rede)."""

    # O usuário logado (o mesmo objeto em todas as telas dele).
    user = None

    def login(self, user_id):
        """Liga esta tela ao usuário user_id: as telas do mesmo usuário (duas janelas, duas
        abas) dividem o mesmo User (self.user), com os atributos dele e o broadcast."""
        self.logout()
        self.user = self._server._user(user_id)
        with self.user._lock:
            self.user.sessions.append(self)

    def logout(self):
        """Solta o usuário desta tela (sozinho, ao fechar)."""
        if self.user is not None:
            self._server._leave(self.user, self)
            self.user = None

    def _work(self):
        self._main = threading.current_thread()
        try:
            self.started()
            self.loop()
        except Exception as exc:  # uma sessão com erro não derruba as outras
            log("erro na sessão", self.number, "->", repr(exc))
        finally:
            try:
                self.closed()
            except Exception as exc:
                log("erro em closed da sessão", self.number, "->", repr(exc))
            self.logout()
            self._server._ended(self.number)


class User:
    """O usuário logado, dividido pelas telas dele (Session.login). Guarde nos atributos o
    que vale para todas (o carrinho, as preferências); mexa com `with user.lock:` quando
    duas telas podem mexer ao mesmo tempo."""

    def __init__(self, user_id):
        self.id = user_id
        self.sessions = []
        self._lock = threading.Lock()

    @property
    def lock(self):
        return self._lock

    def broadcast(self, function):
        """Roda function(session) na thread de cada tela do usuário (atualizar todas)."""
        with self._lock:
            sessions = list(self.sessions)
        for session in sessions:
            session.post(lambda s=session: function(s))


class _Server:
    """O processo das sessões: lê o stdin e entrega cada mensagem à sessão dela."""

    def __init__(self, session_class):
        self._class = session_class
        self._ids = itertools.count(1)
        self._write_lock = threading.Lock()
        self._sessions = {}
        self._lock = threading.Lock()
        sys.stdin.reconfigure(encoding="utf-8")
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")

    def _write(self, message):
        text = json.dumps(message, ensure_ascii=False)
        with self._write_lock:
            sys.stdout.write(text + "\n")
            sys.stdout.flush()

    def _ended(self, number):
        with self._lock:
            self._sessions.pop(number, None)

    def _user(self, user_id):
        """O User de user_id (criado na primeira tela que loga)."""
        with self._lock:
            users = self.__dict__.setdefault("_users", {})
            if user_id not in users:
                users[user_id] = User(user_id)
            return users[user_id]

    def _leave(self, user, session):
        """A tela saiu do usuário; sem telas, ele é esquecido."""
        with user._lock:
            if session in user.sessions:
                user.sessions.remove(session)
            empty = not user.sessions
        if empty:
            with self._lock:
                self.__dict__.get("_users", {}).pop(user.id, None)

    def serve(self):
        for line in sys.stdin:
            if not line.strip():
                continue
            message = json.loads(line)
            number = message.pop("session", None)
            if number is None:
                continue
            if message.get("event") == "session_open":
                session = self._class(self, number)
                with self._lock:
                    self._sessions[number] = session
                threading.Thread(target=session._work, name="sessao-%s" % number, daemon=True).start()
                continue
            with self._lock:
                session = self._sessions.get(number)
            if session is None:
                continue
            if message.get("event") == "session_close":
                session._inbox.put({"event": "closed"})
            else:
                session._inbox.put(message)


def serve(session_class):
    """Atende as telas da ponte com --sessions: uma instância de session_class por tela."""
    _Server(session_class).serve()


def log(*args):
    print("[backend]", *args, file=sys.stderr, flush=True)
