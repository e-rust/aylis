package dev.aylis;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Quem chamou. */
public final class ApiUser {
    public final String id;
    public final List<String> permissions;
    /** O que mais vai no token (a empresa, o nome). */
    public final Map<String, Object> claims = new LinkedHashMap<>();

    public ApiUser(Object id, String... permissions) {
        this.id = String.valueOf(id);
        this.permissions = new ArrayList<>(List.of(permissions));
    }

    /** Acrescenta um dado ao token. */
    public ApiUser withClaim(String name, Object value) {
        claims.put(name, ApiValues.plain(value));
        return this;
    }

    public boolean can(String permission) {
        return permissions.contains(permission);
    }

    Map<String, Object> toJson() {
        return Aylis.obj("id", id, "permissions", permissions, "claims", claims);
    }

    static ApiUser from(Object value) {
        if (!(value instanceof Map<?, ?> m)) return null;
        ApiUser user = new ApiUser(ApiValues.string(m.get("id")));
        if (m.get("permissions") instanceof List<?> list) list.forEach(p -> user.permissions.add(String.valueOf(p)));
        if (m.get("claims") instanceof Map<?, ?> claims) claims.forEach((k, v) -> user.claims.put(String.valueOf(k), v));
        return user;
    }
}
