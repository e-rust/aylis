package dev.aylis;

import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.Map;

/** A resposta de uma rota. */
public final class ApiResponse {
    final Map<String, Object> body;
    private final Map<String, Object> headers = new LinkedHashMap<>();

    private ApiResponse(Map<String, Object> body) {
        this.body = body;
        body.put("headers", headers);
    }

    /** 200 com o valor em JSON: um {@code Map} ({@link Aylis#obj}), uma lista, um {@code record}... */
    public static ApiResponse json(Object value) {
        return new ApiResponse(Aylis.obj("json", ApiValues.plain(value)));
    }

    /** O 201 de um cadastro novo. */
    public static ApiResponse created(Object value) {
        return json(value).withStatus(201);
    }

    public static ApiResponse text(String text) {
        return new ApiResponse(Aylis.obj("text", text));
    }

    public static ApiResponse bytes(String contentType, byte[] body) {
        return new ApiResponse(Aylis.obj("base64", Base64.getEncoder().encodeToString(body), "content_type", contentType));
    }

    /** Um arquivo do disco: o servidor o manda aos poucos, e o download pode continuar de onde parou. */
    public static ApiResponse file(String path, String contentType) {
        return new ApiResponse(Aylis.obj("file", path, "content_type", contentType));
    }

    public static ApiResponse noContent() {
        return new ApiResponse(Aylis.obj());
    }

    public ApiResponse withStatus(int status) {
        body.put("status", status);
        return this;
    }

    public ApiResponse withHeader(String name, String value) {
        headers.put(name, value);
        return this;
    }

    /** O navegador grava com este nome, em vez de abrir. */
    public ApiResponse withDownload(String name) {
        body.put("download", name);
        return this;
    }
}
