// Gerado pelo Aylis: o que aparece na imagem (o ImageLabeler).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.common.model.LocalModel;
import com.google.mlkit.vision.common.InputImage;
import com.google.mlkit.vision.label.ImageLabel;
import com.google.mlkit.vision.label.ImageLabeler;
import com.google.mlkit.vision.label.ImageLabeling;
import com.google.mlkit.vision.label.custom.CustomImageLabelerOptions;
import com.google.mlkit.vision.label.defaults.ImageLabelerOptions;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Labels implements Call.Item {
    @Override
    public JSONObject run(final Call call) throws Exception {
        final String model = call.request.optString("model");
        final float confidence = (float) call.request.optDouble("min_confidence", 0.5);
        final int max = call.request.optInt("max_results");
        ImageLabeler labeler = Clients.get(call, "Labels", new Clients.Maker<ImageLabeler>() {
            @Override
            public ImageLabeler make() {
                if (model.isEmpty()) {
                    return ImageLabeling.getClient(new ImageLabelerOptions.Builder().setConfidenceThreshold(confidence).build());
                }
                CustomImageLabelerOptions.Builder o = new CustomImageLabelerOptions.Builder(new LocalModel.Builder().setAbsoluteFilePath(model).build()).setConfidenceThreshold(confidence);
                return ImageLabeling.getClient((max > 0 ? o.setMaxResultCount(max) : o).build());
            }
        });
        if (Config.PLAY) {
            Modules.ensure(call, "Labels" + model.isEmpty(), labeler);
        }
        JSONArray list = new JSONArray();
        for (ImageLabel l : Tasks.await(labeler.process(InputImage.fromBitmap(call.images.get(0), 0)))) {
            if (max > 0 && list.length() == max) {
                break;
            }
            list.put(new JSONObject().put("text", l.getText()).put("confidence", l.getConfidence()).put("index", l.getIndex()));
        }
        return new JSONObject().put("items", list);
    }
}
