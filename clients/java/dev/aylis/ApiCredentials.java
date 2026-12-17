package dev.aylis;

/** O que o pedido trouxe para se identificar. {@code kind}: {@code token} e {@code openid} (com o
 *  {@code user} já conferido), {@code api_key} (a {@code key}), {@code basic} ({@code name} e
 *  {@code password}) ou {@code custom}. */
public record ApiCredentials(String kind, ApiUser user, String provider, String key, String name, String password) {}
