// Gerado pelo Aylis: os rostos (o FaceDetector).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.vision.common.InputImage;
import com.google.mlkit.vision.face.Face;
import com.google.mlkit.vision.face.FaceContour;
import com.google.mlkit.vision.face.FaceDetection;
import com.google.mlkit.vision.face.FaceDetector;
import com.google.mlkit.vision.face.FaceDetectorOptions;
import com.google.mlkit.vision.face.FaceLandmark;
import android.graphics.PointF;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Faces implements Call.Item {
    /** Na ordem do FaceContour (de 1 a 15). */
    private static final String[] OUTLINES = {"face", "left_eyebrow_top", "left_eyebrow_bottom", "right_eyebrow_top", "right_eyebrow_bottom", "left_eye", "right_eye",
        "upper_lip_top", "upper_lip_bottom", "lower_lip_top", "lower_lip_bottom", "nose_bridge", "nose_bottom", "left_cheek", "right_cheek"};

    private static String part(int type) {
        switch (type) {
            case FaceLandmark.MOUTH_BOTTOM: return "mouth_bottom";
            case FaceLandmark.MOUTH_LEFT: return "mouth_left";
            case FaceLandmark.MOUTH_RIGHT: return "mouth_right";
            case FaceLandmark.LEFT_CHEEK: return "left_cheek";
            case FaceLandmark.RIGHT_CHEEK: return "right_cheek";
            case FaceLandmark.LEFT_EAR: return "left_ear";
            case FaceLandmark.RIGHT_EAR: return "right_ear";
            case FaceLandmark.LEFT_EYE: return "left_eye";
            case FaceLandmark.RIGHT_EYE: return "right_eye";
            case FaceLandmark.NOSE_BASE: return "nose_base";
            default: return "unknown";
        }
    }

    private static double chance(Float value) {
        return value == null ? -1 : value;
    }

    @Override
    public JSONObject run(final Call call) throws Exception {
        final JSONObject r = call.request;
        FaceDetector detector = Clients.get(call, "Faces", new Clients.Maker<FaceDetector>() {
            @Override
            public FaceDetector make() {
                FaceDetectorOptions.Builder o = new FaceDetectorOptions.Builder().setMinFaceSize((float) r.optDouble("min_size", 0.1));
                o.setPerformanceMode(r.optBoolean("accurate") ? FaceDetectorOptions.PERFORMANCE_MODE_ACCURATE : FaceDetectorOptions.PERFORMANCE_MODE_FAST);
                o.setLandmarkMode(r.optBoolean("landmarks") ? FaceDetectorOptions.LANDMARK_MODE_ALL : FaceDetectorOptions.LANDMARK_MODE_NONE);
                o.setContourMode(r.optBoolean("contours") ? FaceDetectorOptions.CONTOUR_MODE_ALL : FaceDetectorOptions.CONTOUR_MODE_NONE);
                o.setClassificationMode(r.optBoolean("classify") ? FaceDetectorOptions.CLASSIFICATION_MODE_ALL : FaceDetectorOptions.CLASSIFICATION_MODE_NONE);
                if (r.optBoolean("tracking")) {
                    o.enableTracking();
                }
                return FaceDetection.getClient(o.build());
            }
        });
        if (Config.PLAY) {
            Modules.ensure(call, "Faces", detector);
        }
        JSONArray list = new JSONArray();
        for (Face f : Tasks.await(detector.process(InputImage.fromBitmap(call.images.get(0), 0)))) {
            JSONObject o = new JSONObject().put("tracking_id", f.getTrackingId() == null ? -1 : f.getTrackingId());
            o.put("pitch", f.getHeadEulerAngleX()).put("yaw", f.getHeadEulerAngleY()).put("roll", f.getHeadEulerAngleZ());
            o.put("smile", chance(f.getSmilingProbability())).put("left_eye_open", chance(f.getLeftEyeOpenProbability())).put("right_eye_open", chance(f.getRightEyeOpenProbability()));
            JSONArray landmarks = new JSONArray();
            for (FaceLandmark l : f.getAllLandmarks()) {
                landmarks.put(Call.point(l.getPosition().x, l.getPosition().y).put("part", part(l.getLandmarkType())));
            }
            JSONArray contours = new JSONArray();
            for (FaceContour c : f.getAllContours()) {
                JSONArray points = new JSONArray();
                for (PointF p : c.getPoints()) {
                    points.put(Call.point(p.x, p.y));
                }
                contours.put(new JSONObject().put("outline", OUTLINES[c.getFaceContourType() - 1]).put("points", points));
            }
            list.put(Call.rect(o.put("landmarks", landmarks).put("contours", contours), f.getBoundingBox()));
        }
        return new JSONObject().put("items", list);
    }
}
