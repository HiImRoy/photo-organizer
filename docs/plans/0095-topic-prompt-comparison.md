# 0095 — 七类题材提示词对照

**状态：已完成。OOF 按预定规则选出 C；131 组内部回归低于 A，不采用新生产配置。**

## 目标与边界

在固定模型、预处理、类别和 owned thumbnail 输入上，对照三套七类题材提示词：A 为当前模型实际使用的最终文本（已包含 `This is a photo of ...` 前缀模板），B 为标准短名词句式，C 为直接、具体可观察的完整描述。诊断端对三套原文直接评分，不再套用模板。以预先固定的三折 group CV 选择候选方案，避免再对已经反复研究过的旧数据做自由探索。

- 固定 SigLIP2 Base INT8 权重/tokenizer、Triangle resize、七个 active topic、当前 224×224 RGB/CHW 与 mean/std 0.5 流程；只消费应用拥有的 `grid-640-v1`（最长边不超过 640）缩略图。不能把源图路径交给模型、预处理器或重试流程。
- 三套 bank 使用相同七类和相同每类 prompt 数；精确文本已由评估负责人提出并经主代理审阅冻结。A 保留当前实际最终文本；B、C 的文本原样直送，不再额外套 `This is a photo of ...`。冻结后不得按结果改写 prompt 或扩展候选集。
- 不换模型、不训练/微调、不改生产 prompt、production threshold、taxonomy、数据库或图库任务；实验结果只形成离线评估和建议，不自动部署或触发全库重分析。
- 输入限于 0094 冻结的 306 个 fit 独立组。旧 131 组只在方案选定、复用本轮已算的 306 fit 分数冻结 refit 阈值后，做一次单向回归检查；它不能用于选择 prompt/阈值，不能称作新盲测或外部验证。

## 评估协议

1. 复核 0094 输入与 group manifest：437 个 active7 独立组中的 306 fit / 131 holdout、七类映射、owned thumbnail SHA、模型资源与预处理版本。run1 输入索引里的 `relativeThumbnailPath` 去掉旧 manifest `relativeImagePath` 的 `images/` 前缀，并相对 0094 run 的 `inputs/images/` 解析。以固定 seed `20261023095` 在 306 个 fit 组内生成并保存三折 group manifest；近重复组不得跨折。先冻结 manifest 和三套 prompt bank，再推理。
2. 对每套 bank、每一折，仅在另外两折为各类别选择阈值：target precision `0.85`；校准部分正组、负组各至少 8，且候选至少预测 8 个组；满足条件时取最大 recall，recall 平局取更高阈值。没有满足支持条件的类别在该折禁用，不产生预测。
3. 合并三折 out-of-fold 预测，按固定七类集合计算 TP/FP/FN 和 micro precision/recall/F1，作为方案选择指标。禁用类别的正例都计为 FN；不得从七类总指标中删除禁用类。macro precision 固定七类求平均，某类没有预测时该类 precision 取 0。同步列出每折的组支持、阈值/禁用状态和逐类指标，避免只报总体分数。
4. 仅按 306 组 OOF 七类 micro F1 选方案。分数完全相同时只按 A、B、C 顺序优先，防止没有收益时增加 prompt 复杂度；不使用 P/R 或其他次级指标打破平局。先在 run 根执行 `python evaluation/evaluate_cv.py cv --raw-a execution/fit-bank-A.json --raw-b execution/fit-bank-B.json --raw-c execution/fit-bank-C.json`，记录完整分数、阈值、分母、错误样本与 SHA；不得从 macro precision、131 回归或人工挑错中改写选择规则。
5. 选定后运行 `python evaluation/evaluate_cv.py freeze-refit --cv-results evaluation/cv-results.json --output evaluation/refit-candidate.json`。它复用本轮已算的 A 与赢家 306 fit 原始分数分别 refit 阈值，并以 create-new 冻结候选文件；冻结成功后才允许新跑 131。之后对赢家和 A（赢家为 A 时只跑一次）按相同排序/批次协议各新跑原 131 组回归，再运行本轮 C 赢家的命令：`python evaluation/evaluate_cv.py regression --cv-results evaluation/cv-results.json --refit-candidate evaluation/refit-candidate.json --raw-a execution/holdout-bank-A.json --raw-selected execution/holdout-bank-C.json`。不复用 0094 背景分数。131 结果只作回归背景，不参与重选或调参，也不称新盲测。若旧 split 或版本无法核实，应停止该回归并如实报告。

## 文件所有权与产物

- 本计划负责人独占 `docs/plans/0095-topic-prompt-comparison.md`、`evaluation-data/prompt-comparison-2026-10-23-run1/README.md`，并在完成后追加 `docs/handoff/2026-10-22.md`、`docs/model-evaluation.md`、`docs/photo-evaluation.md`。
- 评估负责人独占 run 根 `evaluation-data/prompt-comparison-2026-10-23-run1/prompt-bank.json` 及 run 内 `evaluation/`、`report/`、`qa-evaluation/`。prompt 原文须先交主代理审阅确认，之后冻结。
- 执行负责人独占 Rust 改动及 run 内 `execution/`、`inputs/`、`qa-execution/`。若 run 根目录或任一目标文件已由其他任务创建，先改用新 run 后缀，不能覆盖。
- 所有者只写分配给自己的文件；共享 manifest / prompt hash / 指标定义通过只读引用与主代理协调，不同时编辑共享文件。

## 验收与限制

需核对三折 group 隔离、固定模型/预处理和 owned-thumbnail 边界、prompt bank 完整性、OOF 复算、所有七类分母及 SHA 链；按变更范围运行 Rust 定向测试和静态检查。没有 UI 变更时不做浏览器视觉验收；若需视觉验收，遵守当前 CUA 对 `fil[本机绝对路径已省略]

最终报告简洁列出方案与 OOF 数字、阈值/disabled 类、131 回归结果、检查结果、未运行检查和限制。结论只适用于本地既有标注组及本次固定实验，不代表随机全图库准确率或生产质量保证。

## 完成结果

- 306 组固定三折 OOF：A `74/14/363`（TP/FP/FN，micro F1 `0.281905`，macro P `0.404762`）；B `77/15/360`（`0.291115`，`0.241324`）；C `77/12/360`（`0.292776`，`0.247431`）。按预注册的唯一选择指标，C 以约 1.1 个百分点胜过 A；这是实验候选赢家，不代表生产采用。C 的 306 组 refit 阈值为人像 `0.001259803`、风光 `0.000643017`，建筑、静物、动物、植物、抽象禁用并按规则计 FN。
- 旧 131 组一次性内部回归：A `35/7/160`、micro F1 `0.295359`；C `32/8/163`、micro F1 `0.272340`。C 比 A 低约 2.3 个百分点，因此保持现行生产配置，不按这组数据重选为 A 或 B、不调阈值。
- 输入/冻结门禁、raw SHA 和独立逐样本复算通过；Rust fmt、all-target Clippy、semantic-evaluate 定向测试 4/4、siglip2 定向测试 3 passed / 4 ignored 通过。all-target Rust 测试 206 passed / 2 failed / 4 ignored；两项 Windows junction/symlink 权限错误用 `--exact` 重现。评估/renderer QA 11/11、`py_compile` 和 HTML 静态匿名性审计通过。真实浏览器视觉验收未运行；检查边界与限制见本地 [run README](../../evaluation-data/prompt-comparison-2026-10-23-run1/README.md)。
