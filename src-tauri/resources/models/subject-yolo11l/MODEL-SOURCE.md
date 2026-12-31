# YOLO11l 主体检测模型

- 模型：YOLO11l，COCO 80 类，25.3M 参数，FP32
- 上游权重：[Ultralytics/YOLO11 `yolo11l.pt`](https://huggingface.co/Ultralytics/YOLO11)，
  SHA-256 `9ebd0e09d59811db4b1d61e2bc6730649608b1ac47f8dd01e2da6bca7c20023f`
- 导出：`ultralytics 8.4.230` / `torch 2.15.0+cpu` / `onnx 1.23.2`，
  `export(format="onnx", imgsz=640, dynamic=False, simplify=False, opset=17, batch=1)`
- 许可证：AGPL-3.0（Ultralytics 权重与导出图）。本项目为个人自用，不分发模型服务。
- 输入约定：`images`，`[1, 3, 640, 640]` NCHW RGB，0–1 归一化；
  缩略图按最长边 640 等比缩放后 letterbox 到 640×640，填充色 RGB(114, 114, 114)
- 输出约定：`output0`，`[1, 84, 8400]`；前 4 行为 `cx, cy, w, h`（单位为 640 输入像素），
  第 4–83 行为 80 类 sigmoid 概率。**不含 NMS**，需在调用侧按类做 NMS（IoU 0.45）。

## 与 PicoDet 的差异

| 项     | PicoDet-S 320                   | YOLO11l 640                               |
| ------ | ------------------------------- | ----------------------------------------- |
| 输入   | 320×320 直接拉伸                | 640×640 letterbox（保比例）               |
| 后处理 | 图内已完成后处理，输出 `[N, 6]` | 输出原始张量，需自行解码 + NMS            |
| 坐标   | 输入空间                        | 输入空间，需按 letterbox 比例映射回缩略图 |

PhotoOrganizer 仅将 COCO 检测结果聚合为中文主体标签，不保存检测框、原图副本或身份特征。

## 校验

| 文件               | SHA-256                                                            |
| ------------------ | ------------------------------------------------------------------ |
| `yolo11l_640.onnx` | `bbda00a6837332d5a747c0b70e0fec67bedea299b526dccb7489aa37b99159b5` |
| `coco80.txt`       | `bd17f1ee35d5f3c862a4894605855abbb9dda4b0621fdb0ac4c2c8c7bb7e730a` |
