# Local eye-state models

Xuan uses two unmodified, CPU-executed ONNX files in its optional local analysis worker.
No image or result is sent to the model publishers. The Windows build includes each
model directly in the viewer and appends both licenses to the installed quick start file.

| Asset | Source and license | SHA-256 |
| --- | --- | --- |
| `yunet.onnx` | [OpenCV Zoo YuNet, 2023mar](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) · [MIT](YuNet-LICENSE.txt) · Copyright © 2020 Shiqi Yu | `8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4` |
| `face-landmarks.onnx` | [MediaPipe Face Landmarker](https://ai.google.dev/edge/mediapipe/solutions/vision/face_landmarker) · [ONNX conversion, revision 337d582](https://huggingface.co/senty-au/face_landmarks_detector-ONNX/tree/337d58218b5b1cc597ca3c67360880b920f6ce7b) · [Apache 2.0](MediaPipe-LICENSE.txt) · Copyright © Google LLC | `7d6e82dee82a1dca5fbddb282b3cc74571833a530de317fc22ae325c3358beeb` |

The [model card](https://huggingface.co/senty-au/face_landmarks_detector-ONNX) documents the TFLite source,
conversion and input/output shapes. Xuan computes lid separation locally on the preview and discards
the landmarks after each evaluation. Head pose, reflections, occlusion and small faces can affect results.
Unassessed eyes give no evidence about whether the eyes are open.
The viewer never applies review decisions from these models.
