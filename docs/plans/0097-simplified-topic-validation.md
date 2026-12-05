# 0097 — 四类题材与确定性“其他”的离线验证

- 状态：实施中（root 于 2026-10-23 已批准）；本计划只定义协议，派生数据与评估结果由对应 owner 生成。
- 日期：2026-10-23

## 目标与边界

复用现有 446 条标注生成隔离的简化真值副本，保留每条完整 `originalRecord`、可用的 `sourceManifestRecord` 和原 `topic_labels`；另建严格对应旧 437 条评估输入的 manifest，沿用原 306 fit / 131 holdout 和已有 raw A 分数。本轮只新增离线脚本、JSON、报告及 run README，不改生产代码、模型、prompt、阈值、margin、原标注导出、冻结评估、用户数据库或原图，不新增标注、不重推理、不训练、不下载依赖。新 evaluation manifest 只引用已有 owned thumbnail 的路径和 SHA，不复制缩略图文件。

`photo_other` 只作为成功完成的题材分析没有任何 active4 primary 时的确定性 fallback，不是模型候选或分数。验证是既有数据上的内部回归，不是新盲测或外部泛化结论。

## 已核实来源与哈希

以下 SHA-256 已对磁盘文件实际计算；注释导出哈希同时匹配 input manifest 内冻结的 `sourceSnapshots`。input manifest 所列 437 张 `grid-640-v1` 缩略图逐张核验均与记录 SHA 一致（437/437），fit/holdout ID 无重叠、遗漏或未分配。

| 来源                                                                                  | SHA-256                                                            |
| ------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| `preprocess-calibration-2026-10-23-run2/inputs/annotations-source-old.json`（200 条） | `d13281e8205d06963a584a20d85f82da962e0dd2cfed627de3ee0e5845bc065d` |
| `.../inputs/annotations-source-recent.json`（246 条）                                 | `c2068497f6aff6c1b8255e51fceb5485648f48b1b74375769a652dd5ec9532f1` |
| `.../inputs/source-manifest-old.json`                                                 | `f43c292c9a6a24e6dd5a9af028d4a26f3aa41beabfdc0922733802a24ef0f413` |
| `.../inputs/source-manifest-recent.json`                                              | `803520c13618f038726cd78f631ed2498dd0b2c3273b681663000a0808c59b02` |
| `.../inputs/input-manifest.json`（437 条）                                            | `9eb756572762a7efd05b0fa440d994568493b6d74877b5ca2d08fcdcb0f0d85b` |
| `.../calibration/split-manifest.json`（306/131；其 input hash 匹配上一行）            | `7c72638f418daf0160f2e76077520bf2a3e39114af1c0d516012e3de6a11f337` |
| 0095 `execution/fit-bank-A.json`（306 成功，21 prompts/样本，CPU batch 4）            | `b099ecda977c21aec925b8f68521b744472197d2969a40905344d8da780bf0dc` |
| 0095 `execution/holdout-bank-A.json`（131 成功，21 prompts/样本，CPU batch 4）        | `5a09d4fbed0cae1c187d681de9e4b481f1b503cbf6736bd93b436ba90bfbda8b` |

两份 annotation snapshot 共 446 条：442 confirmed、4 uncertain；审计记录 `retired_photo_vehicle` 排除 5 条。冻结的 437 样本正是 442 confirmed 去除这 5 条后的集合。0095 的 131 条已被多轮研究，只能作为旧内部回归集；306 fit 是已暴露数据。该 raw A 是 0095 的 v6 / 21-prompt 既有输出，未跑 0096 的 portrait gate、subject 或 crop 链路；结果必须标为 topic-only 规则回归，不能称完整 v7 生产验证。

## 冻结数据与真值规则

在生成任何新指标前，先把本节映射、active4、现有生产阈值/margin、raw 哈希、split 哈希和指标口径写入新 run 的只读 protocol 并计算其 SHA；之后不得改阈值、margin、prompt、样本或选取规则。

1. active4 固定为 `photo_portrait`、`photo_landscape`、`photo_wildlife`、`photo_still_life`，现有类阈值依次固定为 0.22、0.18、0.22、0.21。每个旧 A bank 题材分数严格按已有 sigmoid 后三条 prompt 分数做 `f32` 累加并除以 3；仅四类参与原拒识 gate，`f32(top1-top2) >= 0.035`，同分按原 7 类顺序打破（静物特写优先于动物）。每条 confirmed 的 `simplifiedLabels` 保留原标签与 active4 的交集（多标签命中全部保留）；若交集为空，且原标签命中 0096 冻结的任一退役题材（含 `photo_architecture`、`photo_macro`、`photo_abstract`、`photo_street`、`photo_vehicle` 等）或原 annotation 含 unknown token / 437 evaluation manifest 的 `originalUnknown=true`，映射为唯一 `photo_other`。annotation token 和 manifest 的 `originalUnknown` 分开保留、分开统计，不能互相覆盖或伪造。`photo_other` 与 active4 互斥。完整原记录、`originalLabels`、状态、备注、人数及来源 ID 始终保留；`sourceManifestRecord` 按源文件原样复制，源文件无记录时不合成。
2. uncertain / `review_required` 记录保留原状态、原标签和复核字段，不派生 `photo_other`，并标为 `evaluationIncluded=false`。5 条 `retired_photo_vehicle` 记录也进入 446 条派生副本、保留原记录和排除原因，标为 `evaluationIncluded=false`；不能加入 437 评估集或从历史副本删掉。
3. 437 evaluation manifest 必须逐 ID、group ID、缩略图 SHA、原标签和 split 对照旧 input/split manifest；不重切、不加入 5 条排除项或 4 条 uncertain。它的 `expectedLabels` 为简化标签，`originalLabels` 为旧多标签真值，并保留 `originalUnknown`。缩略图路径继续指向源 run 中已 owned 的 ≤640 缩略图，不复制、不解码图片，也不解析源照片。

核实的 437 真值分布：active4 GT 覆盖 407 张（portrait 123、landscape 145、wildlife 44、still life 167；其中 67 张有多个 active4 标签），仅 `photo_other` 30 张（27 张 retired-only、3 张原 unknown）。fit 中 other 24、holdout 中 other 6；holdout 没有原 unknown。存在 active4 的同时还含退役标签的记录有 112 张，派生时必须保留 active4 命中。

## 评估口径与执行顺序

- 复用上述冻结 raw A，不重新推理。仅对 active4 使用当前生产类阈值和 margin；竞争集仅 active4，沿用生产拒识规则。只有成功完成且启用的记录在无 active4 命中时才投影为 `photo_other`；失败、pending、uncertain、disabled 仍无 primary。`photo_other` 不参加打分或 margin。
- 对每条成功样本按同一 top active4 候选和冻结 gate 记互斥 truth table：`accepted`、`threshold_only_failure`、`margin_only_failure`、`both_failure`；分别给数量，不调参、不重选提示词。fallback 的 other 数另列。
- scalar primary 对照多标签 GT：四类逐类 TP/FP/FN 的分母按各自 GT 标签数计算；另单列图片级 any-hit（预测 active4 是否属于该图任一 `originalLabels ∩ active4`，active4 图像分母 407）。不把多标签真值压成单一类别，也不把 label-level recall 和 image-level hit 混成一个准确率。分别报告 306 fit 与 131 旧 holdout，不合并成新验证估计；另列总体描述性计数。
- 单列预测为 `photo_other` 的总数、其 GT 为 active4 的污染唯一图片数及比例、GT 为 retired-only 与 unknown 的分拆。`photo_other` 的映射一致率只叫 fallback agreement，不叫模型准确率；另外列四类召回、错类和拒识/覆盖，避免 other 类占比造成整体数字虚高。若题材初选 portrait 数为 0，可说明本批不会触发后续 portrait gate，但仍不代表 native 全链路已验证。
- 先冻结并哈希 protocol，再执行纯离线副本生成与 raw 复算；对照源计数、split、标签映射和 SHA 后写报告。禁止按结果调参、改 prompt、重选 bank 或移样本。报告显著标注历史数据重复使用、holdout 非盲、raw prompt/分析版本不同、未覆盖 portrait gate/subject/crop。

## 产物与验收

建议新目录 `evaluation-data/simplified-topics-2026-10-23-run1/`。同任务可协作创建或使用该 run 根；所有输出文件逐个 create-new，目标文件已存在时换新文件名或新 run，绝不覆盖。目录包含 `inputs/simplified-annotations.json`（446 条 annotation-derived JSON）、`inputs/simplified-evaluation-manifest.json`（437 条仅引用 owned thumbnail 的 manifest）、冻结 protocol、确定性简化/复算脚本、评估报告及 README。原 `preprocess-calibration`、`prompt-comparison` 和 source export 全程只读。

文件所有权：data owner 负责 `inputs/simplified-annotations.json`、`inputs/simplified-evaluation-manifest.json`、preparation script、`qa-data/`；scoring owner 负责 `evaluation/protocol.json`、`evaluation/replay_evaluation.py`、`evaluation/results.json`、`qa-evaluation/test_replay_evaluation.py`、`report/summary.md`、`report/index.html`；本文作者独占本计划和新 run README。各 owner 只写分配路径，root 负责 review 和整体验收。

root 批准本计划后再执行；验收需确认 446 条原记录完整可还原、442/4 状态计数、5 条 exclusion 保留、437 ID 和 306/131 split 完全不变、标签变换符合互斥规则、缩略图哈希零差异、raw/model/protocol 哈希可追溯，以及报告正确区分 scalar-primary、多标签 GT 与 deterministic fallback。只做文档格式和 diff 检查；新离线逻辑另按批准后的变更范围做必要校验，不运行应用全套测试。
