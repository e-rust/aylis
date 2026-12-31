// Gerado pelo Aylis: os objetos (o ObjectDetector).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.common.model.LocalModel;
import com.google.mlkit.vision.common.InputImage;
import com.google.mlkit.vision.objects.DetectedObject;
import com.google.mlkit.vision.objects.ObjectDetection;
import com.google.mlkit.vision.objects.ObjectDetector;
import com.google.mlkit.vision.objects.custom.CustomObjectDetectorOptions;
import com.google.mlkit.vision.objects.defaults.ObjectDetectorOptions;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Objects implements Call.Item {
    @Override
    public JSONObject run(Call call) throws Exception {
        final JSONObject r = call.request;
        ObjectDetector detector = Clients.get(call, "Objects", new Clients.Maker<ObjectDetector>() {
            @Override
            public ObjectDetector make() {
                boolean tracking = r.optBoolean("tracking");
                String model = r.optString("model");
                if (model.isEmpty()) {
                    ObjectDetectorOptions.Builder o = new ObjectDetectorOptions.Builder().setDetectorMode(tracking ? ObjectDetectorOptions.STREAM_MODE : ObjectDetectorOptions.SINGLE_IMAGE_MODE);
                    if (r.optBoolean("multiple")) {
                        o.enableMultipleObjects();
                    }
                    if (r.optBoolean("classify")) {
                        o.enableClassification();
                    }
                    return ObjectDetection.getClient(o.build());
                }
                CustomObjectDetectorOptions.Builder o = new CustomObjectDetectorOptions.Builder(new LocalModel.Builder().setAbsoluteFilePath(model).build());
                o.setDetectorMode(tracking ? CustomObjectDetectorOptions.STREAM_MODE : CustomObjectDetectorOptions.SINGLE_IMAGE_MODE);
                o.setClassificationConfidenceThreshold((float) r.optDouble("min_confidence", 0.5));
                if (r.optInt("max_results") > 0) {
                    o.setMaxPerObjectLabelCount(r.optInt("max_results"));
                }
                if (r.optBoolean("multiple")) {
                    o.enableMultipleObjects();
                }
                if (r.optBoolean("classify")) {
                    o.enableClassification();
                }
                return ObjectDetection.getClient(o.build());
            }
        });
        JSONArray list = new JSONArray();
        for (DetectedObject d : Tasks.await(detector.process(InputImage.fromBitmap(call.images.get(0), 0)))) {
            JSONArray labels = new JSONArray();
            for (DetectedObject.Label l : d.getLabels()) {
                labels.put(new JSONObject().put("text", l.getText()).put("confidence", l.getConfidence()).put("index", l.getIndex()));
            }
            list.put(Call.rect(new JSONObject().put("tracking_id", d.getTrackingId() == null ? -1 : d.getTrackingId()).put("labels", labels), d.getBoundingBox()));
        }
        return new JSONObject().put("items", list);
    }
}
