// Gerado pelo Aylis: os pontos do corpo (o PoseDetector).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.vision.common.InputImage;
import com.google.mlkit.vision.pose.PoseDetection;
import com.google.mlkit.vision.pose.PoseDetector;
import com.google.mlkit.vision.pose.PoseLandmark;
import com.google.mlkit.vision.pose.accurate.AccuratePoseDetectorOptions;
import com.google.mlkit.vision.pose.defaults.PoseDetectorOptions;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Poses implements Call.Item {
    /** Na ordem do PoseLandmark (de 0 a 32). */
    private static final String[] PARTS = {"nose", "left_eye_inner", "left_eye", "left_eye_outer", "right_eye_inner", "right_eye", "right_eye_outer", "left_ear", "right_ear",
        "mouth_left", "mouth_right", "left_shoulder", "right_shoulder", "left_elbow", "right_elbow", "left_wrist", "right_wrist", "left_pinky", "right_pinky", "left_index",
        "right_index", "left_thumb", "right_thumb", "left_hip", "right_hip", "left_knee", "right_knee", "left_ankle", "right_ankle", "left_heel", "right_heel",
        "left_foot_index", "right_foot_index"};

    @Override
    public JSONObject run(Call call) throws Exception {
        final boolean accurate = call.request.optBoolean("accurate");
        final boolean tracking = call.request.optBoolean("tracking");
        PoseDetector detector = Clients.get(call, "Poses", new Clients.Maker<PoseDetector>() {
            @Override
            public PoseDetector make() {
                if (accurate) {
                    return PoseDetection.getClient(new AccuratePoseDetectorOptions.Builder().setDetectorMode(tracking ? AccuratePoseDetectorOptions.STREAM_MODE : AccuratePoseDetectorOptions.SINGLE_IMAGE_MODE).build());
                }
                return PoseDetection.getClient(new PoseDetectorOptions.Builder().setDetectorMode(tracking ? PoseDetectorOptions.STREAM_MODE : PoseDetectorOptions.SINGLE_IMAGE_MODE).build());
            }
        });
        JSONArray list = new JSONArray();
        for (PoseLandmark l : Tasks.await(detector.process(InputImage.fromBitmap(call.images.get(0), 0))).getAllPoseLandmarks()) {
            JSONObject o = Call.point(l.getPosition().x, l.getPosition().y).put("z", l.getPosition3D().getZ());
            list.put(o.put("part", PARTS[l.getLandmarkType()]).put("confidence", l.getInFrameLikelihood()));
        }
        return new JSONObject().put("items", list);
    }
}
