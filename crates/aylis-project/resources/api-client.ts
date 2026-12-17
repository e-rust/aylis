// {{title}}: o cliente da API, com uma função por rota. Sem dependências: vale no navegador, no
// Node, no Bun e no Deno. Gerado pelo Aylis da documentação da API: não edite.

type Values = Record<string, unknown>;

interface Parts {
  path?: Values;
  query?: Values;
  headers?: Values;
  json?: unknown;
  form?: Values;
  body?: BodyInit;
  type?: string;
}

/** Por que um pedido não deu certo. A `message` já serve para o usuário. */
export class ApiFault extends Error {
  /** O status da resposta; 0: a API não respondeu. */
  readonly status: number;
  /** Os campos recusados, com o motivo de cada um. */
  readonly fields: { field: string; message: string }[];
  /** O corpo da resposta, como veio. */
  readonly body: string;

  constructor(status: number, message: string, fields: { field: string; message: string }[] = [], body = "") {
    super(message);
    this.name = "ApiFault";
    this.status = status;
    this.fields = fields;
    this.body = body;
  }
}

/** Um evento de uma rota que avisa (SSE). */
export interface ApiEvent {
  event: string;
  id: string;
  data: string;
}

/** Um formulário (`multipart/form-data`): os arquivos vão como estão, e uma lista, com o nome repetido. */
function formOf(values: Values): FormData {
  const form = new FormData();
  for (const [name, value] of Object.entries(values)) {
    if (value === undefined || value === null) continue;
    const list = Array.isArray(value) && value.every((v) => v instanceof Blob || (typeof v === "string" && !v.startsWith("[")));
    for (const one of list ? value : [value]) {
      if (one instanceof Blob) form.append(name, one, (one as File).name || name);
      else form.append(name, typeof one === "object" ? JSON.stringify(one) : String(one));
    }
  }
  return form;
}

class ApiBase {
  /** O endereço da API; vazio: o da própria página. */
  base: string;
  protected credential?: { header: string; value: string; protocols?: string[] };

  constructor(base: string) {
    this.base = base.replace(/\/+$/, "");
  }

  /** Manda o token em todos os pedidos. */
  signIn(token: string): void {
    this.credential = { header: "Authorization", value: `Bearer ${token}`, protocols: ["bearer", token] };
  }

  /** Esquece a credencial. */
  signOut(): void {
    this.credential = undefined;
  }

  private addressOf(path: string, parts: Parts): string {
    for (const [name, value] of Object.entries(parts.path ?? {})) {
      const text = String(value ?? "");
      if (["", ".", ".."].includes(text)) throw new ApiFault(0, `${name}: o valor não pode ser "${text}"`);
      path = path.replaceAll(`{${name}}`, encodeURIComponent(text));
    }
    const query = new URLSearchParams();
    for (const [name, value] of Object.entries(parts.query ?? {})) {
      for (const one of Array.isArray(value) ? value : [value]) if (one !== undefined && one !== null) query.append(name, String(one));
    }
    const text = query.toString();
    return this.base + path + (text ? `?${text}` : "");
  }

  private async fetchRoute(method: string, path: string, parts: Parts, signal?: AbortSignal): Promise<Response> {
    const headers: Record<string, string> = {};
    for (const [name, value] of Object.entries(parts.headers ?? {})) if (value !== undefined && value !== null) headers[name] = String(value);
    if (this.credential) headers[this.credential.header] = this.credential.value;
    // Sem o Content-Type: o fetch o escreve, com a marca entre as partes.
    let body = parts.form ? formOf(parts.form) : parts.body;
    if (parts.json !== undefined) {
      body = JSON.stringify(parts.json);
      headers["Content-Type"] = "application/json";
    } else if (body !== undefined && parts.type) {
      headers["Content-Type"] = parts.type;
    }
    const address = this.addressOf(path, parts);
    let response: Response;
    try {
      response = await fetch(address, { method, headers, body, signal });
    } catch (error) {
      if (signal?.aborted) throw error;
      throw new ApiFault(0, error instanceof Error ? error.message : String(error));
    }
    if (response.ok) return response;
    const text = await response.text();
    let problem: any;
    try {
      problem = JSON.parse(text);
    } catch {
      problem = undefined;
    }
    const fields = Array.isArray(problem?.errors) ? problem.errors : [];
    const title = problem?.title || problem?.message || `HTTP ${response.status}`;
    throw new ApiFault(response.status, [title, ...fields.map((f: any) => (f.field ? `${f.field}: ${f.message}` : f.message))].join("\n"), fields, text);
  }

  /** A resposta como veio. */
  fetchRaw(method: string, path: string, parts: Parts): Promise<Response> {
    return this.fetchRoute(method, path, parts);
  }

  async fetchJson<T>(method: string, path: string, parts: Parts): Promise<T> {
    return (await (await this.fetchRoute(method, path, parts)).json()) as T;
  }

  async fetchDone(method: string, path: string, parts: Parts): Promise<void> {
    await (await this.fetchRoute(method, path, parts)).body?.cancel();
  }

  /** O navegador não manda cabeçalhos num WebSocket: a credencial vai no subprotocolo. */
  openSocket(path: string, parts: Parts): WebSocket {
    const address = this.addressOf(path, parts);
    const url = new URL(address, (globalThis as any).location?.href);
    url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
    return new WebSocket(url, this.credential?.protocols ?? []);
  }

  /** Lê os eventos até a conexão acabar, ou até o `signal` (então termina com o erro dele). */
  async readEvents(path: string, parts: Parts, each: (event: ApiEvent) => void, signal?: AbortSignal): Promise<void> {
    const response = await this.fetchRoute("GET", path, parts, signal);
    if (!response.body) return;
    const reader = response.body.getReader();
    const decoder = new TextDecoder();
    let waiting = "";
    for (;;) {
      const { value, done } = await reader.read();
      if (done) return;
      const blocks = (waiting + decoder.decode(value, { stream: true })).split("\n\n");
      waiting = blocks.pop() ?? "";
      for (const block of blocks) {
        const found: ApiEvent = { event: "message", id: "", data: "" };
        const data: string[] = [];
        for (const line of block.split("\n")) {
          const at = line.indexOf(":");
          if (at <= 0) continue;
          const text = line.slice(at + 1).replace(/^ /, "");
          const name = line.slice(0, at);
          if (name === "data") data.push(text);
          else if (name === "event") found.event = text;
          else if (name === "id") found.id = text;
        }
        if (data.length) each({ ...found, data: data.join("\n") });
      }
    }
  }
}

/** {{title}}: `const api = new {{api}}("https://..."); api.signIn(token);` */
export class {{api}} extends ApiBase {
  // {{groups}}

  /** `base`: onde a API atende. */
  constructor(base = "{{origin}}") {
    super(base);
  }
  // {{key}}
}
