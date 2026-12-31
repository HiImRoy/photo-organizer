# 语义模型评估

## 当前选择

当前 MVP 语义运行时由随包的 `Places365-ResNet18` 和 `SigLIP2-Base-Patch16-224` 组成：Places365 提供环境与可观察场景证据，SigLIP 2 提供摄影题材候选证据、文本编码和 768 维检索向量。所有模型都使用 ONNX Runtime CPU provider；模型、图片、embedding、标签和诊断均在本地处理，不上传。

| 候选                           | 代码/权重许可        | 体积与能力                                    | Windows 分发判断                          |
| ------------------------------ | -------------------- | --------------------------------------------- | ----------------------------------------- |
| Places365 ResNet-18            | MIT                  | 45.6 MB；365 类场景叶子证据                   | 已选择；聚合为环境证据                    |
| SigLIP 2 Base Patch16/224 INT8 | Apache-2.0           | 约 360.5 MB；零样本图文匹配、768 维 embedding | 已选择为默认题材模型；模型与 runtime 随包 |
| SqueezeNet ONNX                | Apache-2.0           | 约 5 MB；ImageNet 单标签                      | 类别覆盖不足                              |
| OpenAI CLIP ViT-B/32           | MIT / MIT            | 超过 300 MB；零样本能力成熟                   | 包体、内存和 CPU 成本过高                 |
| MobileCLIP                     | Apple 仓库与模型许可 | 小型图文模型                                  | 需额外导出、许可归档和 Windows 验证       |

## 分类协议

0095 及此前冻结评估所用的生产 taxonomy 是 `photo-organizer-photography-topics-v6`：七个单一 `primary` 候选为 `photo_portrait`、`photo_landscape`、`photo_architecture`、`photo_still_life`、`photo_wildlife`、`photo_macro`（界面显示“植物”）和 `photo_abstract`。`photo_street`、`photo_vehicle` 当时只为兼容旧数据保留读取能力；`unknown` 是拒识/评估语义，不是自动生成的 `photo_abstract`。`indoor`/`outdoor` 是独立环境证据；主体层含 `single_person`、`multiple_people`、`animal`、`plant`、`food`、`scenery`，其中 `scenery` 由高置信 `photo_landscape` 派生。旧的 `person`、`group`、`portrait`、`pet` 和 `unknown` 仍按兼容规则读取。v6 的分数、prompt 和历史报告继续按其原口径解释；当时 SigLIP2 Base analysis version 为 `photo-organizer-semantic-topic-candidates-siglip2-v6`。

0096 批准的新产品合同将 active primary 收敛为 `photo_portrait`、`photo_landscape`、`photo_wildlife` 和 `photo_still_life`（显示名“静物特写”），并新增有效 scalar primary `photo_other`（“其他（含抽象）”）。旧 canonical ID 继续可读，不批量重写旧手动标签。自动任务只有在启用且成功完成后，才可在四类没有 active primary 时将 effective primary 投影为 photo_other；pending、running、failed、disabled 和未分析状态保持无 primary。手动选择 photo_other 合法，旧手动退役题材只改变 effective 投影，保留 manual source 与原存储值。新四类沿用既有 7-prompt 文本和顺序中的四类竞争，photo_other 不进入 prompt，也不生成合成相似度、置信度或 SemanticLabelResult。0095 及更早报告仍是原 taxonomy 下的冻结证据，0096 不重算或重新解释这些指标；实现和最终验证状态见 [0096 计划](plans/0096-topic-simplification.md)。

SigLIP 2 使用每类多条版本化英文提示词的匹配 logits，经 sigmoid 后用独立阈值与候选间隔做拒识；Places365 365 类叶子概率按映射聚合，使用最低分数与类间隔门槛；主体模型在任务层只通过明确映射补充人像、动物、静物特写和植物题材，风景由题材结果派生。模型输出分数仅用于当前模型内排序和阈值评测，不能未经标注集校准直接解释为准确率。

## 资源完整性

默认 SigLIP 2 资源（SO400M/14-384，双塔 INT8）：`vision_model_int8.onnx` 约 414 MB，SHA-256
`75aafa7f17d15cf3c7ab9335ac87832f7e01b7391fdfa33263d4b1e80eff51ce`；
`text_model_int8.onnx` 约 678 MB，SHA-256
`3423f71ad99e102bf3c389fb0ebafd181faec6dedef9e28ddf17ecc6852e0397`；
`tokenizer.json` SHA-256
`cb9140fae3ac5122c972d37adf83e1248471a38147ad76f8215c8872c6fd8322`。
完整来源、许可证和 tokenizer 资源见
`src-tauri/resources/models/siglip2-so400m-patch14-384/MODEL-SOURCE.md`。
（历史 SigLIP 2 Base `siglip2-base-patch16-224` 与 PicoDet `subject-picodet` 已不再随包分发。）

- `model-int8.onnx`：24,281,512 bytes；SHA-256 `10921310ddef06557ec1598d1260470a0a4db53f70ffe0deb60b946dcad6d27a`
- `tokenizer.json`：SHA-256 `6d9109cc838977f3ca94a379eec36aecc7c807e1785cd729660ca2fc0171fb35`
- `onnxruntime.dll`：14,131,232 bytes；SHA-256 `8a1aad8d59d02a5337d4e3f5bbd1158c3f7bf84fe3b3f0052f957dd3e75a91cb`

运行时在加载前验证模型、tokenizer 与 ONNX Runtime DLL；失败时返回 `model_unavailable`，不生成标签。来源和许可证归档在 `src-tauri/resources/models/` 与 `src-tauri/resources/runtime/`。

## 2026-08-07 CPU 基准

受测输入为仓库 `src-tauri/icons/` 中 48 个 PNG 测试资源，不包含个人图片；release 优化、batch size 1，实际后端为 CPU。最终实测：失败 0，平均单图 23.83 ms，P50 23.11 ms，P95 30.70 ms，吞吐 41.97 张/秒。报告中的真实样例包括 `128x128.png` → 产品 0.346 / 抽象 0.344 / 截图 0.335 / 文档 0.295，以及 `32x32.png` → 抽象 0.369 / 产品 0.350 / 截图 0.350 / 动物 0.315。

完整 JSON：`docs/benchmarks/tinyclip-cpu-2026-08-07.json`（历史 TinyCLIP 基准，不代表当前默认模型）。

该数据只描述本机单次工程基准，不代表其他设备，也不构成分类质量或准确率声明。峰值内存仍未接入该历史报告。授权真实摄影集上的质量评测另见下文；该 CPU 工程基准不能替代它。

## 基准入口

当前基准入口只接受应用拥有的 `grid-640-v1` 缩略图。若手头是源图库，应先用隔离的导入基准生成应用缩略图；直接把源图目录传给语义基准会被拒绝。

```powershell
cargo run --manifest-path src-tauri/Cargo.toml --bin import-benchmark -- --images "test-data/manual-verification-20260808/Parent 库" --data-dir "target/s2-benchmark"
cargo run --manifest-path src-tauri/Cargo.toml --bin semantic-benchmark -- --images "target/s2-benchmark/app-data/thumbnails" --model places365 --backend cpu --batch-size 4 --warmup-batches 1
```

报告记录模型名称/版本/哈希、实际 selected backend、配置批大小、warm-up 样本数、已测批次数、失败批次数、样本/失败数、平均/P50/P95、吞吐和最多八个样例预测及原始候选证据。模型不可用时明确返回不可用，不伪造性能；当前峰值显存仍未接入报告。

## 当前质量评测实现

`semantic-evaluate` 默认加载 SigLIP 2，按 `--batch-size` 批量读取评测目录，记录每张图片的完整题材候选分数，并可用 `--calibrate` 运行逐类阈值候选和“标签阈值 + 拒识 margin”联合扫描。校准目标默认 precision 0.85、每类正、负样本各至少 8 张；此 CLI 的门槛按图片数计算，不做独立组去重，也不生成 fit/validation split。样本不足只生成未完成状态，不会修改 `src-tauri/src/topics.rs`。报告 schema 为 2，并记录当前模型对应的分数语义。该 CLI 尚未直接接入离线标注器的 schema 3 JSON。

0089 的 2026-10-23 active8 结果是 taxonomy v6 前的历史验证：schema 3 导出由 wrapper 切分为 99 fit / 99 validation，六个 eligible 类在每 split 均满足至少 8 个独立组正、负例；动物和交通支持不足而排除，未使用 CLI `--calibrate`。当时 SigLIP2 analysis v4 与 production9 阈值对 198 个 confirmed 输入全部拒识（九题材预测数均为 0，`unknownRatio=1.0`）；raw production9 Top-1/Top-3 为 49.49%/77.27%，分母为 198 条混合标注记录。active8 fit-only 阈值候选在 99 validation 接受 26 张、正确 25 张，条件 precision 96.15%、接受 coverage 26.26%；六类 micro precision/recall 为 91.43%/23.02%。候选漏检明显，不是部署准确率或生产可用结果；没有训练权重或写回阈值。分母和 TP/FP/FN 见 [0089 计划](plans/0089-annotated-topic-calibration.md) 及历史 run 报告。

0092 在用户移除交通题材后，使用同一批 recent-v1 GT 与原始 raw 分数作 active7 范围派生复算：从 244 confirmed 中排除 3 条含 vehicle 的待复核记录，2 条原 uncertain 仍排除，剩 241 个独立组。原六类冻结阈值候选 TP/FP/FN 为 45/10/276，micro precision/recall 为 81.82%/14.02%；primary 接受 45 张、正确 39 张、已知错类 6 张。动物有 34 个正例但无冻结阈值。沿用的 production 七类阈值与 margin `0.035` 对 241 张全部拒识。此结果只重算题材范围，没有再推理、拟合、调参或训练，不是新的独立验证，也不覆盖旧 active8 报告；详见 [active7 复算说明](../evaluation-data/recent-validation-2026-10-23-run1/README.md)。

```powershell
npm.cmd run evaluate:photos
```

## 后续质量门槛

- 仅使用获明确授权的本地目标领域样本，逐类报告 precision、recall、coverage 和混淆，并由人工复核阈值候选；本轮用户已明确授权所述本地照片缓存和桌面真值导出，数据仍留在 Git ignored 的本机评估目录。
- 校准截图/文档、多人/人像、产品/静物、风光/建筑、动物/植物等易混类别的提示词与阈值；街拍和交通工具已退出现行题材目录。
- 增加峰值内存、冷启动、多轮稳态和扫描并发下的 CPU 占用。
- DirectML/GPU/NPU 只有在实际 provider 初始化、正确性和安装包 smoke 全部通过后才可显示。

## 授权摄影集评估工具

`semantic-evaluate` 使用被 Git 排除的 `evaluation-data/` 目录读取按稳定标签 ID 组织的摄影图片，输出逐类数量、Top-1/Top-3、多标签 micro/macro precision/recall、unknown 比例、混淆、每张图片的完整原始相似度、加载/推理/端到端耗时，以及 Windows 可取得的峰值工作集和 CPU 统计。详细目录约定、命令和指标定义见 `docs/photo-evaluation.md`。

用户标注 JSON 与 `semantic-evaluate` 现有目录输入之间尚无通用导入接口。0089 使用独立 ignored run 和本地映射处理 schema 3 active8 真值；0092 则在保存的 raw 分数上派生 active7 范围结果。此前“没有授权集”的说明属于历史状态；本地数据授权只覆盖这次明确指定的样本，不扩大为图库自动评估。两次结果都不足以声称生产准确率或泛化结论。

## 0093 评分链路核查（2026-10-23）

在两批 446 条标注中，442 条满足 `confirmed && !review_required`；排除 5 条含已退役交通题材的记录后，对 437 个独立组的既有 raw 分数作只读统计。七类全部低于各自当前生产阈值（0.18–0.22）；仅 3 项通过 margin 0.035，但仍被绝对阈值拒识。生产阈值与旧冻结候选阈值 0.00079–0.01592 相差约 13–278 倍，逐类比例不同。这是评分尺度差异的证据，不是质量指标或根因证明。

本地源码链路使用应用 owned thumbnail，按 RGB、224×224、CatmullRom、CHW 与 mean/std 0.5 预处理；模型资源里的 SigLIP 配置写 `resample=2`（BILINEAR）。两个合成 fixture 上，以相同 Rust 解码 RGB 比较两种 resize，tensor 和同一 INT8 ONNX graph 输出均有可测差异。独立 Python 对本地图的 affine logit/cosine 关系、单次 sigmoid、三 prompt 均值和 primary gate 做数值核对通过；这只证明本地 INT8 graph 与后处理的自洽，不能代替 Hugging Face FP32 reference。尚未证实 resize 差异是图库低分或拒识的原因；生产模型、prompt、阈值及图库数据未改。详细数值、SHA、检查限制见 [0093 run 报告](../evaluation-data/scoring-chain-2026-10-23-run1/README.md) 与 [执行计划](plans/0093-scoring-chain-audit.md)。

## 0094 预处理修正与分组校准（2026-10-23）

SigLIP2 Base 的预处理版本升至 v6。Rust Triangle resize 在 5 个合成 RGB fixture 上与本地 Pillow BILINEAR 的最大像素差不超过 1 个 uint8 值，但不保证逐像素相同。对已有两批标注的 437 个独立组预先冻结 306 fit / 131 holdout；仅在人像、风光、动物上得到 fit 候选。一次 holdout 中，人像 TP/FP/FN 为 18/3/24，风光 18/5/32，动物 3/0/8；建筑、静物、植物、抽象无候选，按不预测计入漏检。七类合计 39/8/156，micro precision/recall 为 83.0%/20.0%。只有人像通过预设点估计门槛，但其 21 个预测的 precision 区间较宽，仍只建议人工复核。

primary margin 候选为 0.0，接受覆盖仅 22.9%；production 阈值未改，旧、新评分在 holdout 上均全部拒识。旧 baseline 使用 production9/27 prompts，新 run 使用 active7/21 prompts，且 INT8 prompt batching 与预处理同时不同，Top-1/Top-3 各差一张不能归因于插值。数据均曾被研究过，所以这是预先冻结的内部验收，不是全新盲测或外部验证；unknown 的 3 条真值全在 fit，holdout 没有 unknown，不能评拒识质量。未训练模型、未自动更新阈值或触发图库重分析，也未评估人像 subject/crop 完整链路。逐类数字、错例与检查限制见 [0094 run 报告](../evaluation-data/preprocess-calibration-2026-10-23-run2/README.md) 和 [计划](plans/0094-topic-preprocess-calibration.md)。

## 0095 提示词对照：OOF 选择与一次性回归（2026-10-23）

固定 SigLIP2 Base INT8、Triangle、active7 和 owned 640 缩略图，对三套 21-prompt bank 做固定三折 group OOF。A/B/C 的七类 TP/FP/FN 分别是 `74/14/363`、`77/15/360`、`77/12/360`，micro F1 为 `0.281905`、`0.291115`、`0.292776`；按唯一预注册指标选出 C，较 A 高约 1.1 个百分点。C 的 306 组 refit 仅人像与风光有阈值；建筑、静物、动物、植物和抽象禁用，计入全部七类指标。

随后对已研究过的原 131 组按冻结阈值只回归一次：A `35/7/160`、micro F1 `0.295359`；C `32/8/163`、`0.272340`。回归中 C 低于 A 约 2.3 个百分点，但该结果不能改变预定 OOF 赢家，也不作为新的盲测结论；生产仍用现行提示词与阈值，没有采用新配置。固定样本、协议、类级结果及验证限制见 [0095 run 报告](../evaluation-data/prompt-comparison-2026-10-23-run1/README.md) 和 [计划](plans/0095-topic-prompt-comparison.md)。

## 0097 四类题材与确定性 other 的 topic-only 回放（2026-10-23）

用 446 条历史标注建立保留原记录的简化副本，并在固定 437 条（306 fit / 131 已研究 holdout）上复用 0095 A bank 分数。没有新增标注、推理或训练；生产四类阈值、margin 与 prompt 均冻结。437/437 都未接受 active4 primary，确定性 fallback 预测 other；四类逐类 TP/FP/FN 分别为 0/0/123、0/0/145、0/0/44、0/0/167，图片级 any-hit 为 0/407。真实 other 为 30 张，fallback TP/FP/FN 为 30/407/0；fallback agreement 为 6.9%，true-other fallback coverage 为 100%，二者描述确定性规则投影，不是模型准确率。

分数最高的 landscape classScore 约 0.059884，仍低于冻结阈值 0.18；总体拒绝分区为仅 threshold 失败 1、threshold 与 margin 均失败 436。3 张 other 的 annotation unknown token 与 manifest `originalUnknown` 同时为真，来源字段独立记录但不能相加。raw 只有 v6 topic scores，没有 v7 portrait subject/crop gate 输入；虽有 83 个 portrait top1 候选但无 accepted portrait primary，本次仍只是历史 topic-only 回归，不验证完整 v7 链路、盲测或外部泛化。逐 split 指标、校验和及 QA 记录见 [0097 run README](../evaluation-data/simplified-topics-2026-10-23-run1/README.md)、[静态报告](../evaluation-data/simplified-topics-2026-10-23-run1/report/summary.md) 和 [冻结计划](plans/0097-simplified-topic-validation.md)。
