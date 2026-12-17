package dev.aylis;

import java.util.Map;

/** Um arquivo enviado. O nome é o que quem enviou disse: nunca o use para montar um caminho. */
public final class ApiFile {
    private final ApiContext ctx;
    private final String field;
    private final int index;
    public final String name;
    public final String contentType;
    public final long size;

    ApiFile(ApiContext ctx, String field, int index, Map<?, ?> value) {
        this.ctx = ctx;
        this.field = field;
        this.index = index;
        name = ApiValues.string(value.get("name"));
        contentType = ApiValues.string(value.get("content_type"));
        size = ApiValues.whole(value.get("size"));
    }

    public byte[] bytes() {
        return ctx.pieces("file", Aylis.obj("name", field, "index", index));
    }

    /** Grava no disco, sem passar pela memória deste programa. */
    public void save(String path) {
        ctx.ask("save_file", Aylis.obj("name", field, "index", index, "path", path));
    }
}
