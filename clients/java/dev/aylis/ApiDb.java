package dev.aylis;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** O banco da API (o {@code Database} do projeto), com o pool e o usuário nas triggers. Os parâmetros
 *  vão em pares: {@code db.query("select * from x where id = :id", "id", 3)}. */
public final class ApiDb {
    /** O trabalho de uma transação. */
    public interface Job<T> {
        T run(ApiDb db) throws Exception;
    }

    private final ApiContext ctx;
    private final String name;

    ApiDb(ApiContext ctx, String name) {
        this.ctx = ctx;
        this.name = name;
    }

    private Object ask(String op, String sql, Object[] params) {
        return ctx.ask(op, Aylis.obj("db", name, "sql", sql, "params", ApiValues.plain(Aylis.obj(params))));
    }

    /** As linhas, cada uma com as colunas pelo nome. */
    public List<Map<String, Object>> query(String sql, Object... params) {
        Map<?, ?> found = (Map<?, ?>) ask("query", sql, params);
        List<?> columns = (List<?>) found.get("columns");
        List<Map<String, Object>> rows = new ArrayList<>();
        for (Object row : (List<?>) found.get("rows")) {
            Map<String, Object> one = new LinkedHashMap<>();
            for (int i = 0; i < columns.size(); i++) one.put(String.valueOf(columns.get(i)), ((List<?>) row).get(i));
            rows.add(one);
        }
        return rows;
    }

    /** A primeira linha, ou {@code null}. */
    public Map<String, Object> first(String sql, Object... params) {
        List<Map<String, Object>> rows = query(sql, params);
        return rows.isEmpty() ? null : rows.get(0);
    }

    /** A primeira coluna da primeira linha, ou {@code null}. */
    public Object value(String sql, Object... params) {
        List<?> rows = (List<?>) ((Map<?, ?>) ask("query", sql, params)).get("rows");
        return rows.isEmpty() ? null : ((List<?>) rows.get(0)).get(0);
    }

    /** Roda um comando e devolve quantas linhas mudou. */
    public long execute(String sql, Object... params) {
        return ApiValues.whole(ask("execute", sql, params));
    }

    /** Tudo ou nada: confirma quando {@code job} termina; uma exceção desfaz. */
    public <T> T transaction(Job<T> job) throws Exception {
        ctx.ask("begin", Aylis.obj("db", name));
        T result;
        try {
            result = job.run(this);
        } catch (Throwable e) {
            ctx.ask("rollback", null);
            throw e;
        }
        ctx.ask("commit", null);
        return result;
    }
}
