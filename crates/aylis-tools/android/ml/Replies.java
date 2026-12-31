// Gerado pelo Aylis: as respostas sugeridas (o SmartReply).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.nl.smartreply.SmartReply;
import com.google.mlkit.nl.smartreply.SmartReplyGenerator;
import com.google.mlkit.nl.smartreply.SmartReplySuggestion;
import com.google.mlkit.nl.smartreply.TextMessage;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Replies implements Call.Item {
    @Override
    public JSONObject run(Call call) throws Exception {
        List<TextMessage> messages = new ArrayList<TextMessage>();
        JSONArray list = call.request.getJSONArray("messages");
        for (int i = 0; i < list.length(); i++) {
            JSONObject m = list.getJSONObject(i);
            long time = m.optLong("time") > 0 ? m.getLong("time") : System.currentTimeMillis() - (list.length() - i) * 1000L;
            String user = m.optString("user").isEmpty() ? "user" : m.getString("user");
            messages.add(m.optBoolean("mine") ? TextMessage.createForLocalUser(m.getString("text"), time) : TextMessage.createForRemoteUser(m.getString("text"), time, user));
        }
        SmartReplyGenerator client = SmartReply.getClient();
        try {
            if (Config.PLAY) {
                Modules.ensure(call, "Replies", client);
            }
            JSONArray out = new JSONArray();
            for (SmartReplySuggestion s : Tasks.await(client.suggestReplies(messages)).getSuggestions()) {
                out.put(s.getText());
            }
            return new JSONObject().put("suggestions", out);
        } finally {
            client.close();
        }
    }
}
