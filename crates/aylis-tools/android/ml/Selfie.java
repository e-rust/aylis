// Gerado pelo Aylis: as pessoas separadas do fundo (o SelfieSegmenter).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.vision.common.InputImage;
import com.google.mlkit.vision.segmentation.Segmentation;
import com.google.mlkit.vision.segmentation.SegmentationMask;
import com.google.mlkit.vision.segmentation.Segmenter;
import com.google.mlkit.vision.segmentation.selfie.SelfieSegmenterOptions;
import org.json.JSONObject;

public final class Selfie implements Call.Item {
    @Override
    public JSONObject run(Call call) throws Exception {
        final boolean tracking = call.request.optBoolean("tracking");
        Segmenter segmenter = Clients.get(call, "Selfie", new Clients.Maker<Segmenter>() {
            @Override
            public Segmenter make() {
                return Segmentation.getClient(new SelfieSegmenterOptions.Builder().setDetectorMode(tracking ? SelfieSegmenterOptions.STREAM_MODE : SelfieSegmenterOptions.SINGLE_IMAGE_MODE).build());
            }
        });
        SegmentationMask mask = Tasks.await(segmenter.process(InputImage.fromBitmap(call.images.get(0), 0)));
        mask.getBuffer().rewind();
        return call.cutout(call.images.get(0), mask.getBuffer().asFloatBuffer());
    }
}
