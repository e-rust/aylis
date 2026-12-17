package dev.aylis;

/** Quem está ligado num grupo, ou as conexões de um usuário. */
public final class ApiSockets {
    private final ApiContext ctx;
    private final String by;
    private final String who;

    ApiSockets(ApiContext ctx, String by, String who) {
        this.ctx = ctx;
        this.by = by;
        this.who = who;
    }

    /** Manda a todos (um {@code ApiMessage}, um texto, bytes ou um valor, que vai em JSON). Devolve
     *  quantos. */
    public int send(Object message) {
        return (int) ApiValues.whole(ctx.ask("sockets", Aylis.obj(by, who, "message", ApiMessage.from(message))));
    }

    public int count() {
        return (int) ApiValues.whole(ctx.ask("sockets", Aylis.obj(by, who)));
    }

    public void close() {
        ctx.ask("sockets", Aylis.obj(by, who, "close", true));
    }
}
