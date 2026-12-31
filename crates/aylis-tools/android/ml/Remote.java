// Gerado pelo Aylis: os modelos por língua, baixados do Google.
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.common.model.DownloadConditions;
import com.google.mlkit.common.model.RemoteModel;
import com.google.mlkit.common.model.RemoteModelManager;
import java.util.TreeSet;
import org.json.JSONArray;
import org.json.JSONObject;

/** O check_model, o download_model, o delete_model e o models. */
abstract class Remote<T extends RemoteModel> {
    final Class<T> type;

    Remote(Class<T> type) {
        this.type = type;
    }

    abstract T model(String language) throws Exception;

    abstract String language(T model);

    void ensure(String language) throws Exception {
        T model = model(language);
        RemoteModelManager manager = RemoteModelManager.getInstance();
        if (!Tasks.await(manager.isModelDownloaded(model))) {
            Tasks.await(manager.download(model, new DownloadConditions.Builder().build()));
        }
    }

    JSONObject run(Call call) throws Exception {
        String action = call.request.getString("model_action");
        RemoteModelManager manager = RemoteModelManager.getInstance();
        if (action.equals("list")) {
            TreeSet<String> names = new TreeSet<String>();
            for (T m : Tasks.await(manager.getDownloadedModels(type))) {
                names.add(language(m));
            }
            return new JSONObject().put("names", new JSONArray(names));
        }
        String name = call.request.optString("name");
        T model = model(name);
        if (action.equals("download")) {
            ensure(name);
        } else if (action.equals("delete")) {
            Tasks.await(manager.deleteDownloadedModel(model));
        }
        boolean there = Tasks.await(manager.isModelDownloaded(model));
        return new JSONObject().put("name", name).put("state", there ? "available" : "downloadable");
    }

    static IllegalArgumentException unknown(String language) {
        return new IllegalArgumentException("o ML Kit não tem a língua {0}\u0001" + language);
    }
}
