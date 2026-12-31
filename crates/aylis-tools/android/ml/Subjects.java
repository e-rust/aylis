// Gerado pelo Aylis: o que está em destaque separado do fundo (o SubjectSegmenter).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.vision.common.InputImage;
import com.google.mlkit.vision.segmentation.subject.Subject;
import com.google.mlkit.vision.segmentation.subject.SubjectSegmentation;
import com.google.mlkit.vision.segmentation.subject.SubjectSegmentationResult;
import com.google.mlkit.vision.segmentation.subject.SubjectSegmenter;
import com.google.mlkit.vision.segmentation.subject.SubjectSegmenterOptions;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Subjects implements Call.Item {
    @Override
    public JSONObject run(Call call) throws Exception {
        SubjectSegmenter segmenter = Clients.get(call, "Subjects", new Clients.Maker<SubjectSegmenter>() {
            @Override
            public SubjectSegmenter make() {
                SubjectSegmenterOptions.SubjectResultOptions each = new SubjectSegmenterOptions.SubjectResultOptions.Builder().enableConfidenceMask().build();
                return SubjectSegmentation.getClient(new SubjectSegmenterOptions.Builder().enableForegroundConfidenceMask().enableMultipleSubjects(each).build());
            }
        });
        Modules.ensure(call, "Subjects", segmenter);
        SubjectSegmentationResult result = Tasks.await(segmenter.process(InputImage.fromBitmap(call.images.get(0), 0)));
        JSONArray list = new JSONArray();
        for (Subject s : result.getSubjects()) {
            list.put(new JSONObject().put("x", s.getStartX()).put("y", s.getStartY()).put("width", s.getWidth()).put("height", s.getHeight()));
        }
        java.nio.FloatBuffer mask = result.getForegroundConfidenceMask();
        if (mask == null) {
            throw new IllegalStateException("o ML Kit não devolveu a máscara");
        }
        mask.rewind();
        return call.cutout(call.images.get(0), mask).put("items", list);
    }
}
