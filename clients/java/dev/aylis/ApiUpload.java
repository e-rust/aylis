package dev.aylis;

import java.util.Base64;
import java.util.Map;

/** Um arquivo para o campo de um formulário de uma API: os bytes, ou um do disco ({@link #fromFile}).
 *
 *  @param name o nome que a API recebe
 *  @param type o Content-Type; vazio: o da extensão do nome
 *  @param path um arquivo do computador da tela, lido por ela (vazio: os bytes) */
public record ApiUpload(String name, byte[] body, String type, String path) {
    public ApiUpload(String name, byte[] body) {
        this(name, body, "", "");
    }

    /** Um arquivo do computador da tela, lido por ela. É o que serve para um arquivo grande: os bytes
     *  não passam pela ligação entre a tela e o código. */
    public static ApiUpload fromFile(String path) {
        return new ApiUpload("", new byte[0], "", path);
    }

    /** Para o código gerado: o arquivo como vai no pedido. */
    public Map<String, Object> write() {
        if (!path.isEmpty()) return Aylis.obj("path", path, "type", type);
        return Aylis.obj("name", name, "type", type, "body", Base64.getEncoder().encodeToString(body));
    }
}
