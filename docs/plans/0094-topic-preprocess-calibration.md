# 0094 — 修正题材预处理并做分组校准

**状态：已完成；预处理兼容检查、fit 候选与单次 holdout 报告完成，生产阈值保持不变。**

## 目标

按本地 SigLIP 2 配置修正预处理，在已有标注上冻结分组、只用 fit 组产生七类多标签阈值候选，再对本轮 holdout 做一次验收并交付中文报告与错例。只做推理和阈值候选评估，不训练模型、不新增照片。

## 数据与隔离

- 只复用现有两批 446 条标注及其应用拥有的 `≤640` 缓存缩略图。当前最多 442 条满足 `confirmed && !review_required`；4 条 uncertain 排除，5 条含已退役交通题材的记录不进入七类评估。预计至多 437 条独立组；最终数量按冻结 manifest 核实。`unknown=3`，仅足以列出样本，不作可靠的拒识率/unknown 质量结论。
- 对连接后的 SHA/dHash group 预先固定本轮 `group_split_seed=20261023094` 和约 70/30 fit/holdout 划分，先写 manifest 和支持计数，再拟合。每类多标签集合独立计正负支持；支持不足的类不拟合、不下准确率结论。holdout 只评一次，不能参与提示词、阈值或 margin 选择。旧批次已被多轮研究，故本轮 holdout 仅称“预先冻结的内部验收”，不能称全新盲测或外部独立验证。
- 新 run 为 `evaluation-data/preprocess-calibration-2026-10-23-run2/`；执行前再次确认目录只包含本任务骨架。若已有其他任务产物，换新后缀，绝不覆盖。文件所有权互不重叠：source owner 负责 Rust 改动及 run 下 `inputs/`、`inference/`、`qa-preprocess/`、`prepare_inputs.py`；annotator owner 负责 `calibration/`、`report/`、`qa-calibration/`；本计划 owner 只负责计划、评估文档与 run `README.md`。
- 旧 GT/导出、两批图片与 manifests、所有旧 run 和用户数据库保持不动；不读个人原图，不触发图库任务重分析，不添加依赖。文件系统/边界测试只用 `test-data/` 或 test-owned 临时夹具。

## 实施与验收

1. 对照冻结的本地 `preprocessor_config.json`，优先评估 SigLIP 2 Base 用 `image::FilterType::Triangle` 匹配 Pillow BILINEAR；对同一 Rust 解码 RGB fixture 比较像素/tensor，预先接受最大 1 个 uint8 值（归一化后 `2/255`）的实现容差。未满足时继续修正插值实现；即使在容差内，也只称兼容，不称逐像素 bit-exact。使用 owned thumbnail，输入尺寸 224×224、RGB/CHW、mean/std 0.5。隔离影响其他模型的共享 preprocess 路径；更新 analysis/preprocess 版本，避免新旧评分结果混用，但不自动重分析或改数据库。
2. 在校准前冻结模型/权重/tokenizer/prompt/preprocess 配置、代码版本、输入与缓存 SHA、group 集合、split seed 及 raw 输出。记录预处理前后证据，确认只消费应用拥有的 bounded thumbnails。
3. 仅用 fit 组为有足够支持的七类分别拟合多标签候选阈值；target precision `0.85`，正/负各至少 8 个独立组、fit 候选预测不少于 8；在达到 target 的候选中选最大 recall，平局取更高阈值。primary 的互斥 margin 只用 fit 组选择。没有 fit 候选的类标为 disabled；七类总指标中按不预测计，真值正例进入 FN；可另附 supported-only 指标，但须列清纳入类别。不得将标签集合折叠为单类来拟合。production `primary` 仍按现有互斥契约运行，本轮离线候选不会改变 DB schema、筛选或阈值。holdout 计算逐类 P/R、coverage、micro/macro、primary/拒识与错误样本；unknown 只有 3 条，须明确支持不足。
4. 对 Pillow 数值兼容、固定 split 无泄漏、fit/holdout 隔离、支持不足处理、集合指标和冻结输入写合成 QA。每类 holdout 数字门槛在读取评分前预定为 precision `≥0.85`、recall `≥0.25`，正/负各至少 8 个独立组且至少 8 个预测；这只是进入人工复核的最低条件，不是自动部署许可。支持不足、预测数不足、未达标或错例/不确定性尚未解决则只保留候选。无 fit 候选类按七类总指标中的禁用/零预测规则报告。生产阈值不在本计划中自动更新，是否建议变更由验收结果决定并另行评审。

## 完成边界

结论只适用于这两批已反复研究的本地标注与当前冻结模型，不代表随机全图库准确率、外部验证或模型训练效果。`docs/handoff/2026-10-22.md`、model/photo evaluation 文档和 run README 记录最终真实结果、检查与未完成项；不覆盖历史基线。

## 结果

- SigLIP 2 Base 预处理改用 `image::FilterType::Triangle` 线性核，与本地 Pillow BILINEAR 配置在 5 个合成 RGB fixture 上最大相差 1 个 uint8 值（identity fixture 为 0），符合事前 `≤1` 容差；不宣称逐像素 bit-exact。五例平均误差依次为 `0.1450 / 0.1029 / 0 / 0.08369 / 0.00367` uint8。首次 QA 读取的 fixture 路径不符合 test-data 规则，原证据保留；复制 fixture 到 `test-data/` 并修正读取后重跑，属于测试输入路径修正而非算法失败。analysis version 从 v5 升至 v6，taxonomy 保持 v6。
- 437 个有效 active7 独立组已按 seed `20261023094` 冻结为 306 fit / 131 holdout。输入 manifest SHA-256 `9eb756572762a7efd05b0fa440d994568493b6d74877b5ca2d08fcdcb0f0d85b`，split manifest SHA-256 `7c72638f418daf0160f2e76077520bf2a3e39114af1c0d516012e3de6a11f337`。按目录类序（人像、风光、建筑、静物、动物、植物、抽象），fit 正例组为 `81/95/35/115/33/24/54`，holdout 为 `42/50/15/52/11/8/17`；各类正负组均达到 8 个最低支持，植物 holdout 只有 8 个正组，区间估计仍不稳定。437 张 CPU raw inference 成功，失败 0。
- Fit 仅冻结三类候选：人像 `0.0006870846`、风光 `0.0013206941`、动物 `0.0010961457`；建筑、静物、植物、抽象均未达到预设 fit 候选条件，按禁用类处理。冻结候选 SHA-256 为 `c08f17727080f89e9568a50207fb3456cc3388c9b7e89065e27b54f5f7eae369`。
- 131 张 holdout 的 TP/FP/FN：人像 `18/3/24`（21 个预测，P=85.7%、R=42.9%，点估计刚过预设数值门槛；P 的 95% 区间约 65.4%–95.0%，仅进入人工复核，不建议直接上线）；风光 `18/5/32`（P=78.3%、R=36.0%，未过 P 门槛）；动物 `3/0/8`（P=100%、R=27.3%，但只有 3 个预测，未过 ≥8 预测支持门槛）。无 fit 候选的建筑、静物、植物、抽象在七类总体指标中按零预测、全部真值正例计 FN，分别为 `15/52/8/17`。七类总体 TP/FP/FN=`39/8/156`，micro P=83.0%、R=20.0%；该总体包括禁用类漏检，不能用 supported-only 指标替代。
- Fit 选择的 primary margin 为 `0.0`。Holdout 中 primary 接受 30 张、正确 29 张、错类 1 张（条件 P=96.7%、接受覆盖 22.9%）；另有 95 张落在无 fit 候选的类别、6 张低于候选阈值。此条件 precision 不代表整体准确率。unknown 总计 3 条但全部在 fit，holdout unknown=0，无法评估拒识性能。
- 旧 raw 排名 Top-1/Top-3 为 `73/131`、`115/131`，新 raw 为 `72/131`、`114/131`；两者在当前生产阈值下均为 `0/131` 接受。旧 baseline 是 production9/27 prompts 后投影到 active7，新 run 是 active7/21 prompts；INT8 prompt batch、prompt 数/顺序及预处理共同变化，因此排名差一张不能归因于插值单因素。本轮新分数不能证明生产质量改善；任何生产阈值仍未更新。
- source、calibrator、报告独立复算均通过，数据/模型/候选/report 的冻结 SHA 链一致；细节和错例入口见 [run README](../../evaluation-data/preprocess-calibration-2026-10-23-run2/README.md)。旧 GT、导出、素材、manifest、旧 run、图库数据库未修改；无新照片、无模型训练、未触发图库重分析。真实浏览器视觉未验，`fil[本机绝对路径已省略]
