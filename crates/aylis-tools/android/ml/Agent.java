// Gerado pelo Aylis: o agente que chama funções do app (o LanguageAgent).
package dev.aylis.ml;

import com.google.mlkit.genai.common.FunctionArgValue;
import com.google.mlkit.genai.common.FunctionCall;
import com.google.mlkit.genai.prompt.Candidate;
import com.google.mlkit.genai.prompt.Content;
import com.google.mlkit.genai.prompt.FunctionCallPart;
import com.google.mlkit.genai.prompt.FunctionResponsePart;
import com.google.mlkit.genai.prompt.GenerateContentRequest;
import com.google.mlkit.genai.prompt.GenerateContentResponse;
import com.google.mlkit.genai.prompt.GenerativeModel;
import com.google.mlkit.genai.prompt.SystemInstruction;
import com.google.mlkit.genai.prompt.java.GenerativeModelFutures;
import com.google.mlkit.genai.schema.tools.FunctionDeclaration;
import com.google.mlkit.genai.schema.tools.FunctionSchema;
import com.google.mlkit.genai.schema.tools.FunctionType;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * As idas e vindas com o modelo, pelas funções do Prompt: a biblioteca de agentes do Google só
 * aceita funções geradas pelo plugin do Kotlin (AppFunctions), e as daqui vêm do form.
 */
public final class Agent implements Call.Item {
    /** O que já foi dito em cada conversa, enquanto o app roda. */
    private static final Map<String, List<Content>> SESSIONS = new ConcurrentHashMap<String, List<Content>>();
    /** Uma conversa leva só as últimas mensagens: o modelo do aparelho lê poucos milhares de palavras. */
    private static final int REMEMBER = 20;

    /** Um valor do JSON como Map, List, texto, número ou booleano. */
    private static Object plain(Object value) throws JSONException {
        if (value instanceof JSONObject) {
            return map((JSONObject) value);
        }
        if (value instanceof JSONArray) {
            List<Object> list = new ArrayList<Object>();
            for (int i = 0; i < ((JSONArray) value).length(); i++) {
                list.add(plain(((JSONArray) value).get(i)));
            }
            return list;
        }
        return value == JSONObject.NULL ? "" : value;
    }

    private static Map<String, Object> map(JSONObject value) throws JSONException {
        Map<String, Object> map = new HashMap<String, Object>();
        for (Iterator<String> i = value.keys(); i.hasNext();) {
            String key = i.next();
            map.put(key, plain(value.get(key)));
        }
        return map;
    }

    /** Um argumento da função em JSON. */
    private static Object json(FunctionArgValue v) throws JSONException {
        if (v instanceof FunctionArgValue.MapValue) {
            return json(((FunctionArgValue.MapValue) v).getMap());
        }
        if (v instanceof FunctionArgValue.ListValue) {
            JSONArray list = new JSONArray();
            for (FunctionArgValue item : ((FunctionArgValue.ListValue) v).getValues()) {
                list.put(json(item));
            }
            return list;
        }
        return v instanceof FunctionArgValue.BoolValue ? (Object) ((FunctionArgValue.BoolValue) v).getValue()
                : v instanceof FunctionArgValue.IntValue ? (Object) ((FunctionArgValue.IntValue) v).getValue()
                : v instanceof FunctionArgValue.LongValue ? (Object) ((FunctionArgValue.LongValue) v).getValue()
                : v instanceof FunctionArgValue.DoubleValue ? (Object) ((FunctionArgValue.DoubleValue) v).getValue()
                : v instanceof FunctionArgValue.StringValue ? ((FunctionArgValue.StringValue) v).getValue() : JSONObject.NULL;
    }

    private static JSONObject json(Map<String, FunctionArgValue> values) throws JSONException {
        JSONObject out = new JSONObject();
        for (Map.Entry<String, FunctionArgValue> e : values.entrySet()) {
            out.put(e.getKey(), json(e.getValue()));
        }
        return out;
    }

    private static List<String> texts(JSONArray list) throws JSONException {
        List<String> out = new ArrayList<String>();
        for (int i = 0; list != null && i < list.length(); i++) {
            out.add(list.getString(i));
        }
        return out;
    }

    /** O JSON Schema dos argumentos de uma função. */
    private static FunctionSchema schema(JSONObject s) throws JSONException {
        String[] names = {"string", "number", "integer", "boolean", "array", "object"};
        int[] types = {FunctionType.STRING, FunctionType.NUMBER, FunctionType.INTEGER, FunctionType.BOOLEAN, FunctionType.ARRAY, FunctionType.OBJECT};
        int type = FunctionType.STRING;
        for (int i = 0; i < names.length; i++) {
            if (names[i].equals(s.optString("type"))) {
                type = types[i];
            }
        }
        Map<String, FunctionSchema> properties = null;
        JSONObject fields = s.optJSONObject("properties");
        if (fields != null) {
            properties = new HashMap<String, FunctionSchema>();
            for (Iterator<String> i = fields.keys(); i.hasNext();) {
                String name = i.next();
                properties.put(name, schema(fields.getJSONObject(name)));
            }
        }
        JSONObject items = s.optJSONObject("items");
        String description = s.has("description") ? s.getString("description") : null;
        List<String> choices = s.has("enum") ? texts(s.getJSONArray("enum")) : null;
        List<String> required = type == FunctionType.OBJECT ? texts(s.optJSONArray("required")) : null;
        return new FunctionSchema(type, description, properties, required, choices, null, null, items == null ? null : schema(items));
    }

    private static List<FunctionDeclaration> functions(JSONArray list) throws JSONException {
        List<FunctionDeclaration> out = new ArrayList<FunctionDeclaration>();
        for (int i = 0; list != null && i < list.length(); i++) {
            JSONObject f = list.getJSONObject(i);
            String parameters = f.optString("parameters");
            JSONObject schema = parameters.isEmpty() ? new JSONObject().put("type", "object") : new JSONObject(parameters);
            out.add(new FunctionDeclaration(f.getString("name"), f.optString("description"), schema(schema)));
        }
        return out;
    }

    /** O pedido do modelo ao app (o on_call), já como a resposta que volta ao modelo. */
    private static FunctionResponsePart ask(Call call, FunctionCall f) throws Exception {
        JSONObject answer = call.ask(f.getName(), json(f.getArguments()));
        return new FunctionResponsePart(f.getId(), f.getName(), map(answer));
    }

    @Override
    public JSONObject run(Call call) throws Exception {
        JSONObject r = call.request;
        GenerativeModel model = Prompt.model(false);
        try {
            JSONObject answer = GenAi.model(call, Prompt.feature(model));
            if (answer != null) {
                return answer;
            }
            String session = r.optString("session");
            List<Content> said = new ArrayList<Content>();
            if (SESSIONS.containsKey(session)) {
                said.addAll(SESSIONS.get(session));
            }
            said.add(Prompt.content(call));
            List<FunctionDeclaration> functions = functions(r.optJSONArray("functions"));
            int tokens = 0;
            for (int turn = 0; turn < Math.max(1, r.optInt("max_turns", 10)); turn++) {
                GenerateContentRequest.Builder b = new GenerateContentRequest.Builder(new ArrayList<Content>(said));
                if (!r.optString("instructions").isEmpty()) {
                    b.setSystemInstruction(new SystemInstruction(r.getString("instructions")));
                }
                if (!functions.isEmpty()) {
                    b.setTools(functions);
                }
                GenerateContentResponse response = GenAi.wait(GenerativeModelFutures.from(model).generateContent(b.build(), GenAi.partial(call)));
                tokens += response.getUsageMetadata() == null ? 0 : response.getUsageMetadata().getTotalTokenCount();
                Candidate c = response.getCandidates().get(0);
                Content.Builder reply = new Content.Builder().role(Content.Role.MODEL);
                List<FunctionCall> calls = c.getFunctionCalls();
                if (calls == null || calls.isEmpty()) {
                    said.add(reply.text(c.getText()).build());
                    if (!session.isEmpty()) {
                        remember(session, said);
                    }
                    return new JSONObject().put("text", c.getText()).put("candidates", new JSONArray().put(c.getText())).put("reason", Prompt.reason(c.getFinishReason())).put("tokens", tokens);
                }
                Content.Builder answers = new Content.Builder().role(Content.Role.USER);
                for (FunctionCall f : calls) {
                    reply.addPart(new FunctionCallPart(f));
                    answers.addPart(ask(call, f));
                }
                said.add(reply.build());
                said.add(answers.build());
            }
            throw new IllegalStateException("o agente passou do limite de idas e vindas (max_turns)");
        } finally {
            model.close();
        }
    }

    private static void remember(String session, List<Content> said) {
        int from = Math.max(0, said.size() - REMEMBER);
        // Não começa pela resposta de uma função sem o pedido dela.
        while (from > 0 && from < said.size() && (said.get(from).getRole() == Content.Role.MODEL || said.get(from).getParts().get(0) instanceof FunctionResponsePart)) {
            from++;
        }
        SESSIONS.put(session, new ArrayList<Content>(said.subList(from, said.size())));
    }
}
