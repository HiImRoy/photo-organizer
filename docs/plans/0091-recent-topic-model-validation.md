# 0091 — Recent active8 题材模型独立验证

- 状态：验证完成，结果是历史 active8 基线；不构成生产可用结论。
- 目标：用最新 recent 标注批次，对上一 run 冻结的六类 active8 阈值和 margin 做一次独立验证；不拟合、不改生产。

## 输入冻结

只读核验桌面导出 `photo-topic-calibration-2026-10-23-recent-v1-labels.json`：schema 3、dataset `photo-topic-calibration-2026-10-23-recent-v1`，共 246 条，其中 244 条 `confirmed && !review_required`，2 条 uncertain 排除，pending/review 为 0。244 条均为独立组，且与旧 407 个指纹锚点无连接；多标签 98 条、confirmed unknown 为 0。逐类正/负独立组支持：人像 47/197、风光 93/151、建筑 25/219、静物 111/133、动物 34/210、植物（内部 ID `photo_macro`）16/228、交通 3/241、抽象 33/211。`people_count` 不进入题材指标。

run `evaluation-data/recent-validation-2026-10-23-run1/` 保存只读的输入快照及验证产物。导出快照 SHA-256 为 `c2068497f6aff6c1b8255e51fceb5485648f48b1b74375769a652dd5ec9532f1`；244 张输入 manifest SHA 为 `803520c13618f038726cd78f631ed2498dd0b2c3273b681663000a0808c59b02`；冻结候选快照 SHA 为 `db410ad8c57bd505c309afea8fe1d7b3a4a5bb46005ea128a6bd31702c07d7fb`。244 张均为匹配 manifest 的 application-owned `≤640` JPEG，完整 SHA/JPEG 尺寸头及组隔离复核通过。桌面导出源 size/mtime/SHA 前后未变。旧未标注的 80 张 holdout 未读、未评分、未当负例；旧 run 和各标注批次未改。

该基线冻结于 production taxonomy `photo-organizer-photography-topics-v5` 与 analysis `photo-organizer-semantic-topic-candidates-siglip2-v4`。严格 validator 对应 `input-private/baseline-source/` 保存的源码快照；后续 taxonomy 变更后不应拿当前源码重跑旧验证，也不得放宽 validator 或改写本报告。

本 run 目录是为本次验证建立的独立 ignored 目录；已有文件均属于本 run 输入/脚本/输出，没有覆盖历史评估数据。后续若同一路径已存在其他 run 的输入或结果，应使用新后缀，不覆盖。

## 冻结推理与结果

模型为 SigLIP2-Base-Patch16-224 INT8/CPU；推理对复制的 application-owned `grid-640-v1` JPEG 执行，max input dimension 640，resize 到 224×224。单次现有 CLI CPU batch 4 推理生成 raw production9 分数，未使用 `--calibrate`。27 个 production9 prompts 与 24 个 active8 overlay prompts、模型/权重/tokenizer、预处理和命令记录在 `logs/inference-run.json`。冻结候选来自旧 run fit，margin 为 0.0；对本批只应用既有阈值，未拟合或调参。

244/244 推理成功。production9 当前 topic 门槛对 244 张全部拒识；raw production9 Top-1/Top-3 命中任一真值分别为 104/244（42.62%）和 195/244（79.92%）。这是排名诊断，不是准确率或概率。

冻结 active8 候选仅有六类阈值：

| 题材                  | GT 正/负组 | TP/FP/FN | Precision | Recall |
| --------------------- | ---------: | -------: | --------: | -----: |
| 人像                  |     47/197 |  24/4/23 |    85.71% | 51.06% |
| 风光                  |     93/151 |  12/0/81 |      100% | 12.90% |
| 建筑                  |     25/219 |   3/0/22 |      100% | 12.00% |
| 静物                  |    111/133 |  1/0/110 |      100% |  0.90% |
| 植物（`photo_macro`） |     16/228 |   0/0/16 |       0%* |     0% |
| 抽象                  |     33/211 |   5/6/28 |    45.45% | 15.15% |

六类合计 TP/FP/FN 为 45/10/280，micro precision/recall 为 81.82%/13.85%；macro precision/recall 为 71.86%/15.34%。模型在这些题材标签中找回 45/325 个真阳性，仍漏掉 280 个。primary 阶段接受 45 张、其中 39 张正确、6 张已知错类：接受结果中 86.67% 正确，但只接受 18.44% 的样本，正确覆盖率 15.98%。该 primary 统计与多标签 micro 指标口径不同。`*` 植物没有预测，precision 按报告约定记为 0。

动物有 34 个真阳性组、交通有 3 个，但冻结候选均无相应阈值，不据此给出候选 precision/recall。confirmed unknown 为 0，无法评估 unknown 误接受。此验证不包括 portrait subject/crop 门控，也不是随机全图库 holdout；素材仅来自按 EXIF 日期选取的 2026 年批次。

## 检查与边界

source 合成 QA 8/8、`py_compile` 通过；run-local 验证逻辑 QA 6/6 通过。独立只读复核确认 244 张输入 SHA/尺寸/分组、导出与候选快照关联 SHA、raw→report→CSV 关联和推理结果一致。未运行全项目测试/build；未触发图库任务重新分析、未写图库数据库，未改模型、权重、生产阈值、prompt 或预处理。

该结果是用户指定 taxonomy 后续调整前的 active8 历史基线。报告见本目录中文 README、`evaluation-report.json`、`raw-production9.json`、`summary.csv`、`input-manifest.json`、`annotations-source.json`、`frozen-candidate-source.json` 与 `logs/inference-run.json`。README 同时列出各产物 SHA；后续 active7 口径应另行标为派生复算，不覆盖此基线。模型 raw sigmoid prompt 分数不是校准概率。
