# 0093 — 题材评分链路核查

**状态：完成（本地 INT8 合成数值核对通过；官方 FP32 reference 对照未完成）。**

## 目标

针对当前 SigLIP 2 题材分析链，核对应用拥有的缩略图如何进入图像预处理、文本 token 与提示词如何构造、ONNX 输出如何解释（包含 scale/bias、sigmoid 与 prompt 聚合），以及活动题材阈值、margin 和生产拒识门控如何衔接。分别报告静态源码合同与数值 reference 对照；只有执行并通过独立数值对照时才称数值链路已验证。

## 范围与不变量

- 使用现有两批标注作为检查样本来源；实际可用数量以 `confirmed && !review_required` 审计为准，不改标注、原 JSON、既有 run、报告或生产数据库。
- 任何图像输入仅可来自应用拥有且边长不超过 640 的缩略图/派生缓存。不得读取个人原图或生成全分辨率像素缓冲；测试 fixture 仅用 `test-data/` 或测试专属临时目录。
- 在新的 ignored 目录 `evaluation-data/scoring-chain-2026-10-23-run1/` 保存本次副本、脚本、证据和报告；若执行前该目录已包含其他任务产物，改用新的 run 后缀，不覆盖。
- 冻结并记录输入、模型/权重、tokenizer、提示词、预处理配置、源码版本和证据 SHA。不得训练、拟合/调整阈值、改模型或旧评估结果，也不触发图库任务重新分析或写图库数据库。
- 静态检查只能说明源码路径与配置；数值等价须通过独立 reference 对照并给出容差、覆盖样本和误差统计。若无可比 reference 或证据不足，清楚记录缺口，不把静态审阅表述成数值验证。

## 验收

记录各阶段输入/输出和源码位置；区分 SigLIP 原始分数、prompt 聚合分数、活动七类候选及生产接受/unknown 结果。报告检查样本数、失败/跳过项、冻结哈希和 reference 对照结论；不得把评分链路核查说成模型质量改善或训练结果。按风险只运行本任务合成 fixture 的定向检查及相关格式、diff 检查，不覆盖旧评估，不要求无关全项目验证。

## 结果

- 两批共 446 条标注，442 条符合 `confirmed && !review_required`；其中 5 条含已退役的交通题材，排除后为 437 条、437 个独立样本组。只读统计既有 raw 分数：七类均无分数达到当前 0.18–0.22 阈值，只有 3 项通过 0.035 margin；这些观察不能单独证明低分根因。
- 静态源码与本地配置核对确认：owned thumbnail 输入经 RGB 预处理为 224×224 CHW，当前 Rust 使用 CatmullRom resize 和 `((u8 / 255) - 0.5) / 0.5` 归一化；本地 `preprocessor_config.json` 标记 resample enum 2（Pillow BILINEAR），构成待兼容性评估的实现差异。21 条活动 prompt（每类 3 条）用长度 64、`<pad>` ID 0 的右侧填充。Joint ONNX 输入为 `input_ids` 和 `pixel_values`，没有独立 `attention_mask` 输入。输出 `logits_per_image` 为 2×21，图像 embedding 维数为 768。
- 在 42 个合成 logit/cosine 点上，独立 Python 拟合的本地 INT8 graph 关系为 `logit ≈ 112.66898357 × cosine - 16.77172768`，最大残差 `8.1179e-6`（容差 `0.01`）。本地后处理对每条 logit 只做一次 sigmoid，再将每类三条 prompt 分数取算术平均；独立 Python 数学核对最大 prompt/topic 分数差分别为 `5.97e-10` / `1.38e-9`，两个合成样本的阈值/margin 决策与生产 gate 一致。此结果仅说明当前 INT8 graph 与本地后处理的内部自洽，不识别训练参数，也不等于官方 FP32 数值对照。
- 同一组 Rust 解码的合成 RGB 像素分别经生产 CatmullRom 和 Pillow BILINEAR resize 后，tensor 平均绝对差为 `0.007498` / `0.020254`；送入同一 INT8 ONNX graph 后，logit 平均绝对差为 `0.116225` / `0.286417`（各两个合成样本）。这证实 resize 实现会影响模型输入与输出；不能据此推断真实图库质量变化或将其认定为所有拒识的根因。
- 本地 Python 缺少 `onnxruntime`、`onnx`、`transformers`、`tokenizers`，且没有原始 FP32 权重，因此官方 Hugging Face / FP32 graph 数值 reference 未跑。本地源码与冻结资源是主证据；SigLIP preprocessor 配置 SHA 为 `9b36b57ebaf20f09bf4c22100ccc21877ea6bfe5aead0c00c59f8af8ccefacfc`，模型 SHA 为 `bfe28fe2ccdb685874586648035ea349593e487ce33bd0939b28813681a8f167`，tokenizer SHA 为 `cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322`。审计时 `semantic.rs` / `topics.rs` SHA 分别为 `659b4d54dc8bd783c7a28cfd8d2e20eb5703de5e7316949d7f358338e02ecc3b` / `d6f46b03fec92d82b6e2d0e6086ce51acabc2169171d999f6350a8983ebca67f`；前者包含本次 test-only 诊断代码，生产 inference 与阈值未改。
- 两个手动 ignored Rust 合成诊断测试、`cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`、定向测试编译、Python AST/独立合成数学校验及 `git diff --check` 通过；Clippy 和完整 Rust suite 未运行。旧 GT、raw、candidate、report、summary 等 SHA 与既有冻结值一致，未修改。完整证据、三份报告 SHA、辅助来源和限制见 [本次 run README](../../evaluation-data/scoring-chain-2026-10-23-run1/README.md)。
