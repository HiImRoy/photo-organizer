# SigLIP 2 Base/16-224 语义模型

- 模型：SigLIP 2 Base，patch16-224，INT8 量化，单图联合导出（vision + text 同一张图）
- 上游权重：[google/siglip2-base-patch16-224](https://huggingface.co/google/siglip2-base-patch16-224)
- ONNX 导出：[onnx-community/siglip2-base-patch16-224-ONNX](https://huggingface.co/onnx-community/siglip2-base-patch16-224-ONNX)
- 许可证：Apache-2.0
- 图像输入：`pixel_values`，`[batch, 3, 224, 224]` float32 NCHW RGB，
  按 `preprocessor_config.json` 的均值/方差归一化
- 文本输入：`input_ids`，`[batch, 64]` int64，pad token `<pad>`（id 0）
- 嵌入维度：768；余弦相似度由两侧 pooled 输出归一化后点积得到
- 用途：AI 语义搜索的图像/文本嵌入。**摄影题材标签保持关闭**，产品中不再提供题材筛选。
- 选型原因：与 SO400M/14-384 相比，同一张 640 缩略图的视觉前向从约 229 ms 降到约 54 ms
  （RTX 3060 Ti / DirectML 实测，4.36 → 18.37 张/秒）。

## 校验

| 文件               | SHA-256                                                            |
| ------------------ | ------------------------------------------------------------------ |
| `model_int8.onnx`  | `bfe28fe2ccdb685874586648035ea349593e487ce33bd0939b28813681a8f167` |
| `tokenizer.json`   | `cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322` |
