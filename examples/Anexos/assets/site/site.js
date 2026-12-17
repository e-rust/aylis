// O site do exemplo, sem biblioteca nenhuma: a própria API o entrega (o ApiFiles do dmPrincipal).
// O token fica só na memória da página: fechar a aba é sair.
const find = (id) => document.getElementById(id);
let token = "";

async function call(method, path, options = {}) {
  const headers = { ...options.headers };
  if (token) headers.authorization = `Bearer ${token}`;
  const reply = await fetch(`/api${path}`, { method, headers, body: options.body });
  if (reply.ok) return reply;
  const problem = await reply.json().catch(() => ({}));
  throw new Error(problem.detail || problem.title || `Erro ${reply.status}`);
}

/** Roda a ação e mostra o erro dela. */
async function attempt(action) {
  find("message").textContent = "";
  try {
    await action();
  } catch (e) {
    find("message").textContent = e.message;
  }
}

function show(signedIn) {
  find("login").hidden = signedIn;
  find("files").hidden = !signedIn;
}

function size(bytes) {
  return bytes < 1024 ? `${bytes} B` : bytes < 1024 * 1024 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

async function download(item) {
  const reply = await call("GET", `/anexos/${encodeURIComponent(item.id)}/conteudo`);
  const url = URL.createObjectURL(await reply.blob());
  const link = document.createElement("a");
  link.href = url;
  link.download = item.name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

async function refresh() {
  const { items } = await (await call("GET", "/anexos")).json();
  // Pelo textContent: o nome veio de quem enviou e nunca vira HTML.
  find("list").replaceChildren(...items.map((item) => {
    const line = document.createElement("li");
    const name = document.createElement("span");
    name.textContent = item.name;
    const bytes = document.createElement("span");
    bytes.textContent = size(item.size);
    const get = document.createElement("button");
    get.textContent = "Baixar";
    get.className = "quiet";
    get.addEventListener("click", () => attempt(() => download(item)));
    line.append(name, bytes, get);
    return line;
  }));
  if (items.length === 0) find("message").textContent = "Nenhum anexo ainda.";
}

find("login").addEventListener("submit", (event) => {
  event.preventDefault();
  const form = event.target;
  attempt(async () => {
    const body = JSON.stringify({ user: form.user.value, password: form.password.value });
    token = (await (await call("POST", "/conta/entrar", { headers: { "content-type": "application/json" }, body })).json()).token;
    form.reset();
    show(true);
    await refresh();
  });
});

find("send").addEventListener("click", () => attempt(async () => {
  const file = find("file").files[0];
  if (!file) throw new Error("Escolha um arquivo.");
  await call("POST", `/anexos?name=${encodeURIComponent(file.name)}`, { headers: { "content-type": "application/octet-stream" }, body: file });
  find("file").value = "";
  await refresh();
}));

find("leave").addEventListener("click", () => {
  token = "";
  find("list").replaceChildren();
  show(false);
});
